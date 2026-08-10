//! ScreenScraper API v2 client.
//!
//! Docs: https://www.screenscraper.fr/webapi2.php?alpha
//!
//! Endpoints used:
//! - `jeuInfos.php` — exact match by ROM name/hash/size, returns full
//!   metadata + media URLs.
//! - `jeuRecherche.php` — fuzzy search by title (fallback when the exact
//!   ROM is not in the database).
//!
//! Every request requires developer credentials (`devid`/`devpassword`);
//! optional user credentials (`ssid`/`sspassword`) raise the rate limits.

use serde_json::Value;

use crate::{MetadataError, ScrapeRequest};

const API_BASE: &str = "https://api.screenscraper.fr/api2";
const SOFTNAME: &str = "kivotos";

/// One scraped result from ScreenScraper.
#[derive(Debug, Clone, Default)]
pub struct ScreenScraperGame {
    pub id: Option<i64>,
    pub title: Option<String>,
    pub synopsis: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genres: Option<String>,
    pub release_date: Option<String>,
    pub rating: Option<f64>,
    pub players: Option<String>,
    pub cover_url: Option<String>,
    pub background_url: Option<String>,
    pub logo_url: Option<String>,
}

/// ScreenScraper API client.
#[derive(Debug, Clone)]
pub struct ScreenScraperClient {
    http: reqwest::Client,
    devid: String,
    devpassword: String,
    ssid: Option<String>,
    sspassword: Option<String>,
    region: String,
    langue: String,
}

impl ScreenScraperClient {
    pub fn new(
        http: &reqwest::Client,
        devid: String,
        devpassword: String,
        ssid: Option<String>,
        sspassword: Option<String>,
        region: &str,
        langue: &str,
    ) -> Self {
        Self {
            http: http.clone(),
            devid,
            devpassword,
            ssid,
            sspassword,
            region: region.to_string(),
            langue: langue.to_string(),
        }
    }

    fn base_params(&self) -> Vec<(&str, String)> {
        let mut p: Vec<(&str, String)> = vec![
            ("devid", self.devid.clone()),
            ("devpassword", self.devpassword.clone()),
            ("softname", SOFTNAME.to_string()),
            ("output", "json".to_string()),
        ];
        if let Some(ssid) = &self.ssid {
            if !ssid.is_empty() {
                p.push(("ssid", ssid.clone()));
            }
        }
        if let Some(sspass) = &self.sspassword {
            if !sspass.is_empty() {
                p.push(("sspassword", sspass.clone()));
            }
        }
        p
    }

    async fn get(&self, endpoint: &str, extra: &[(&str, String)]) -> Result<String, MetadataError> {
        let mut params = self.base_params();
        params.extend(extra.iter().cloned());
        let url = reqwest::Url::parse_with_params(&format!("{API_BASE}/{endpoint}"), params)
            .map_err(|e| MetadataError::Provider(format!("bad url: {e}")))?;
        let resp = self.http.get(url).send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if status.is_client_error() {
            return Err(MetadataError::Provider(format!(
                "screenscraper http {status}: {}",
                first_line(&text)
            )));
        }
        Ok(text)
    }

    /// Fetch game infos by ROM identity (`romnom` + optional md5 + size).
    ///
    /// Falls back to a title search via `jeuRecherche` when the exact ROM is
    /// not registered, then re-queries by `gameid`.
    pub async fn game_infos(&self, req: &ScrapeRequest) -> Result<Option<ScreenScraperGame>, MetadataError> {
        let systemeid = match crate::systemeid::systemeid_for(&req.platform_key) {
            Some(id) => id,
            None => {
                tracing::debug!(
                    platform = %req.platform_key,
                    "no screenscraper systemeid for platform"
                );
                return Ok(None);
            }
        };

        let mut extra = vec![
            ("systemeid", systemeid.to_string()),
            ("romnom", req.file_name.clone()),
            ("romtaille", req.size_bytes.max(0).to_string()),
            ("romtype", rom_type(&req.file_name).to_string()),
        ];
        if let Some(path) = &req.rom_path {
            if let Ok(meta) = std::fs::metadata(path) {
                if meta.len() <= crate::MD5_HASH_LIMIT {
                    if let Some(md5) = crate::media::file_md5(path) {
                        extra.push(("md5", md5));
                    }
                } else {
                    tracing::debug!(
                        size = meta.len(),
                        "skipping md5 hash (file too large for exact match)"
                    );
                }
            }
        }
        extra.push(("region", self.region.clone()));
        extra.push(("langue", self.langue.clone()));

        let text = self.get("jeuInfos.php", &extra).await?;
        if let Some(game) = parse_game_response(&text, &self.region, &self.langue)? {
            return Ok(Some(game));
        }

        // Fallback: fuzzy title search.
        tracing::debug!(title = %req.display_title, "screenscraper: exact rom not found, searching by title");
        if let Some(game_id) = self.search_first(&req.display_title, systemeid).await? {
            let mut extra = vec![
                ("systemeid", systemeid.to_string()),
                ("gameid", game_id.to_string()),
                ("region", self.region.clone()),
                ("langue", self.langue.clone()),
            ];
            // `romtaille` is informational here; pass the real size anyway.
            extra.push(("romtaille", req.size_bytes.max(0).to_string()));
            let text = self.get("jeuInfos.php", &extra).await?;
            if let Some(game) = parse_game_response(&text, &self.region, &self.langue)? {
                return Ok(Some(game));
            }
        }

        Ok(None)
    }

    /// Search games by title; returns the first hit's id.
    async fn search_first(&self, title: &str, systemeid: i64) -> Result<Option<i64>, MetadataError> {
        let extra = vec![
            ("systemeid", systemeid.to_string()),
            ("recherche", title.to_string()),
            ("region", self.region.clone()),
            ("langue", self.langue.clone()),
        ];
        let text = self.get("jeuRecherche.php", &extra).await?;
        let v: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        let Some(response) = v.get("response") else {
            return Ok(None);
        };
        let Some(jeux) = response.get("jeux") else {
            return Ok(None);
        };
        let arr: Vec<Value> = match jeux.get("jeu") {
            Some(Value::Array(a)) => a.clone(),
            Some(Value::Object(o)) => o
                .get("jeu")
                .and_then(|j| j.as_array())
                .cloned()
                .unwrap_or_default(),
            _ => return Ok(None),
        };
        for hit in &arr {
            if let Some(id) = hit.get("id").and_then(|x| x.as_i64()) {
                if id > 0 {
                    return Ok(Some(id));
                }
            }
        }
        Ok(None)
    }

    /// Validate credentials against the live API.
    ///
    /// A deliberately unknown ROM is queried: real credential problems come
    /// back as plain-text French error strings, everything else (including
    /// "no such ROM") means the credentials are accepted.
    pub async fn validate_credentials(&self) -> Result<(), String> {
        let extra = vec![
            ("systemeid", "3".to_string()),
            ("romnom", "kivotos.connection.test".to_string()),
            ("romtaille", "0".to_string()),
            ("region", self.region.clone()),
            ("langue", self.langue.clone()),
        ];
        let text = self
            .get("jeuInfos.php", &extra)
            .await
            .map_err(|e| e.to_string())?;
        let lower = text.to_lowercase();
        for bad in [
            "erreur de login",
            "identifiants developpeur",
            "utilisateur inconnu",
            "mot de passe incorrect",
            "blacklist",
        ] {
            if lower.contains(bad) {
                return Err(format!("ScreenScraper rejected credentials: {}", first_line(&text)));
            }
        }
        // Also catch JSON `header.error` carrying a login failure.
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if let Some(err) = v.pointer("/response/header/error").and_then(|e| e.as_str()) {
                let el = err.to_lowercase();
                if el.contains("login") || el.contains("identifiant") || el.contains("password") {
                    return Err(format!("ScreenScraper rejected credentials: {err}"));
                }
            }
        }
        Ok(())
    }
}

/// Determine `romtype` for ScreenScraper: disc images are `iso`, everything
/// else `rom`.
fn rom_type(file_name: &str) -> &'static str {
    let lower = file_name.to_ascii_lowercase();
    for ext in [
        ".iso", ".chd", ".gcm", ".gdi", ".wbfs", ".wud", ".wux", ".bin", ".cue", ".img", ".cso",
        ".pbp",
    ] {
        if lower.ends_with(ext) {
            return "iso";
        }
    }
    "rom"
}

/// Extract the first line of a multi-line response (errors are one-liners).
fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or(s).trim().to_string()
}

/// Parse a `jeuInfos.php` JSON response into a [`ScreenScraperGame`].
fn parse_game_response(
    text: &str,
    region: &str,
    langue: &str,
) -> Result<Option<ScreenScraperGame>, MetadataError> {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => {
            // Not JSON → provider error message (login, quota, closed, ...).
            return Err(MetadataError::Provider(format!(
                "screenscraper: {}",
                first_line(text)
            )));
        }
    };
    let jeu = match v.pointer("/response/jeu") {
        Some(Value::Object(_)) => v.pointer("/response/jeu").unwrap(),
        _ => return Ok(None),
    };

    let mut out = ScreenScraperGame::default();
    out.id = jeu.get("id").and_then(|x| x.as_i64());

    // Title: prefer the configured region, fall back to SS internal name.
    out.title = first_named(jeu, "noms", &[&format!("nom_{region}"), &format!("nom_{langue}"), "nom_ss", "nom_eu"])
        .or_else(|| jeu.get("nom").and_then(|n| n.as_str()).map(String::from));

    out.synopsis = first_named(jeu, "synopsis", &[&format!("synopsis_{langue}"), "synopsis_en", "synopsis_fr"]);
    out.developer = jeu.get("developpeur").and_then(|v| v.as_str()).map(String::from);
    out.publisher = jeu.get("editeur").and_then(|v| v.as_str()).map(String::from);
    out.release_date = first_named(jeu, "dates", &[&format!("date_{region}"), "date_wor", "date_eu", "date_us"]);
    out.players = jeu.get("joueurs").and_then(|v| v.as_str()).map(String::from);

    if let Some(note) = jeu.get("note").and_then(|v| v.as_str()) {
        out.rating = note.trim().parse::<f64>().ok();
    }

    // Genres: genres_<langue> is an array of {genre_<langue>: "..."}.
    if let Some(genres) = jeu.get("genres") {
        let mut names: Vec<String> = Vec::new();
        let key = format!("genres_{langue}");
        if let Some(arr) = genres.get(&key).and_then(|g| g.as_array()) {
            for g in arr {
                if let Some(name) = g.get(&format!("genre_{langue}")).and_then(|x| x.as_str()) {
                    names.push(name.to_string());
                }
            }
        }
        if names.is_empty() {
            if let Some(arr) = genres.get("genres_en").and_then(|g| g.as_array()) {
                for g in arr {
                    if let Some(name) = g.get("genre_en").and_then(|x| x.as_str()) {
                        names.push(name.to_string());
                    }
                }
            }
        }
        if !names.is_empty() {
            out.genres = Some(names.join(", "));
        }
    }

    // Media URLs.
    if let Some(medias) = jeu.get("medias") {
        // Cover: 2D box (region → world → any 2d).
        if let Some(boxes) = medias.get("media_boitiers_2d").and_then(|m| m.as_object()) {
            out.cover_url = pick_value(
                boxes,
                &[
                    &format!("media_boitier_2d_{region}"),
                    "media_boitier_2d_wor",
                    "media_boitier_2d_eu",
                    "media_boitier_2d_us",
                ],
            );
        }
        if out.cover_url.is_none() {
            if let Some(supports) = medias.get("media_supports_2d").and_then(|m| m.as_object()) {
                out.cover_url = pick_value(
                    supports,
                    &[
                        &format!("media_support_2d_{region}"),
                        "media_support_2d_wor",
                        "media_support_2d_eu",
                    ],
                );
            }
        }
        // Logo: wheel.
        if let Some(wheels) = medias.get("media_wheels").and_then(|m| m.as_object()) {
            out.logo_url = pick_value(
                wheels,
                &[
                    &format!("media_wheel_{region}"),
                    "media_wheel_wor",
                    "media_wheel_eu",
                    "media_wheel_us",
                ],
            );
        }
        // Background: fanart, else screenshot.
        out.background_url = medias
            .get("media_fanart")
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| {
                medias
                    .get("media_screenshot")
                    .and_then(|v| v.as_str())
                    .map(String::from)
            });
    }

    Ok(Some(out))
}

/// Look up a string inside `obj[key]` map by trying candidate keys in order.
///
/// Falls back to the first non-empty value in the map when no candidate
/// matches (e.g. only `nom_us` present while configured region is `eu`).
fn first_named<'a>(obj: &'a Value, key: &str, candidates: &[&str]) -> Option<String> {
    let map = obj.get(key)?.as_object()?;
    for c in candidates {
        if let Some(v) = map.get(*c).and_then(|x| x.as_str()) {
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    for v in map.values() {
        if let Some(s) = v.as_str() {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

/// Pick the first non-empty string value from a map by candidate keys.
fn pick_value(map: &serde_json::Map<String, Value>, candidates: &[&str]) -> Option<String> {
    for c in candidates {
        if let Some(v) = map.get(*c).and_then(|x| x.as_str()) {
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_type_detection() {
        assert_eq!(rom_type("Pokemon Emerald.gba"), "rom");
        assert_eq!(rom_type("FFX.iso"), "iso");
        assert_eq!(rom_type("game.gcm"), "iso");
        assert_eq!(rom_type("game.zip"), "rom");
    }

    #[test]
    fn parses_full_game_response() {
        let json = r#"{
            "response": {
                "header": {"success": "true"},
                "jeu": {
                    "id": 12345,
                    "nom": "Internal Name",
                    "noms": {"nom_ss": "Internal Name", "nom_eu": "Sonic 2 (Europe)"},
                    "editeur": "Sega",
                    "developpeur": "Sonic Team",
                    "joueurs": "1-2",
                    "note": "15.5",
                    "synopsis": {"synopsis_es": "Descripción en español", "synopsis_en": "English desc"},
                    "dates": {"date_eu": "1992-11-21"},
                    "genres": {"genres_es": [{"genre_es": "Plataformas"}, {"genre_es": "Acción"}], "genres_en": [{"genre_en": "Platform"}]},
                    "medias": {
                        "media_screenshot": "https://example.com/ss.jpg",
                        "media_fanart": "https://example.com/fanart.jpg",
                        "media_wheels": {"media_wheel_eu": "https://example.com/wheel.png"},
                        "media_boitiers_2d": {"media_boitier_2d_eu": "https://example.com/box.png"}
                    }
                }
            }
        }"#;
        let g = parse_game_response(json, "eu", "es").unwrap().unwrap();
        assert_eq!(g.id, Some(12345));
        assert_eq!(g.title.as_deref(), Some("Sonic 2 (Europe)"));
        assert_eq!(g.synopsis.as_deref(), Some("Descripción en español"));
        assert_eq!(g.genres.as_deref(), Some("Plataformas, Acción"));
        assert_eq!(g.release_date.as_deref(), Some("1992-11-21"));
        assert_eq!(g.rating, Some(15.5));
        assert_eq!(g.cover_url.as_deref(), Some("https://example.com/box.png"));
        assert_eq!(g.logo_url.as_deref(), Some("https://example.com/wheel.png"));
        assert_eq!(g.background_url.as_deref(), Some("https://example.com/fanart.jpg"));
    }

    #[test]
    fn missing_jeu_is_none() {
        let json = r#"{"response": {"header": {"success": "false", "error": "ROM NON TROUVEE"}}}"#;
        assert!(parse_game_response(json, "eu", "es").unwrap().is_none());
    }

    #[test]
    fn plain_text_error_is_provider_error() {
        let err = parse_game_response("Erreur de login : Verifier vos identifiants developpeur !", "eu", "es");
        assert!(matches!(err, Err(MetadataError::Provider(_))));
    }

    #[test]
    fn fallback_to_english_fields() {
        let json = r#"{
            "response": {"jeu": {
                "noms": {"nom_us": "Zelda"},
                "synopsis": {"synopsis_en": "desc"},
                "dates": {"date_us": "1986-01-01"}
            }}
        }"#;
        // region=eu, langue=es but only US/EN present → fallbacks kick in
        let g = parse_game_response(json, "eu", "es").unwrap().unwrap();
        assert_eq!(g.title.as_deref(), Some("Zelda"));
        assert_eq!(g.synopsis.as_deref(), Some("desc"));
        assert_eq!(g.release_date.as_deref(), Some("1986-01-01"));
    }
}
