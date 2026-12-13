//! ScreenScraper API v2 client.
//!
//! Docs: https://www.screenscraper.fr/webapi2.php?alpha
//!
//! Endpoints used:
//! - `jeuInfos.php` — exact match by ROM hash (CRC32 + MD5) / filename / size,
//!   or direct fetch by `gameid`, returning full metadata + media URLs.
//! - `jeuRecherche.php` — fuzzy title search fallback when the exact ROM is
//!   not registered (or when a manual `query_override` is supplied).
//!
//! Every request requires developer credentials (`devid`/`devpassword`);
//! optional user credentials (`ssid`/`sspassword`) raise the rate limits.

use serde_json::Value;

use crate::media::{strip_title_tags, title_match_score};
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

enum RawResponse {
    Ok(String),
    NotFound,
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

    async fn get(&self, endpoint: &str, extra: &[(&str, String)]) -> Result<RawResponse, MetadataError> {
        let mut params = self.base_params();
        params.extend(extra.iter().cloned());
        let url = reqwest::Url::parse_with_params(&format!("{API_BASE}/{endpoint}"), params)
            .map_err(|e| MetadataError::Provider(format!("bad url: {e}")))?;
        let resp = self.http.get(url).send().await?;
        let status = resp.status();
        let text = resp.text().await?;

        // ScreenScraper returns HTTP 404 when a ROM/game is not in the database.
        // Treat that as NotFound so callers can fall back to title search.
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(RawResponse::NotFound);
        }

        if status.is_client_error() || status.is_server_error() {
            return Err(MetadataError::Provider(format!(
                "screenscraper http {status}: {}",
                first_line(&text)
            )));
        }

        // Plain-text "not found" responses sometimes arrive with HTTP 200.
        let lower = text.to_lowercase();
        if !text.trim_start().starts_with('{')
            && (lower.contains("non trouv") || lower.contains("not found") || lower.contains("erreur : jeu"))
        {
            return Ok(RawResponse::NotFound);
        }

        Ok(RawResponse::Ok(text))
    }

    /// Fetch game infos by ROM identity (`crc` + `md5` + `romnom` + `romtaille`).
    ///
    /// Falls back to a fuzzy title search via `jeuRecherche.php` when the exact
    /// ROM is not registered, then re-queries `jeuInfos.php` by `gameid`.
    /// When `req.query_override` is set, skips exact ROM lookup and searches
    /// directly by the custom query.
    pub async fn game_infos(
        &self,
        req: &ScrapeRequest,
    ) -> Result<Option<ScreenScraperGame>, MetadataError> {
        let systemeid = crate::systemeid::systemeid_for(&req.platform_key);

        // 1. Exact ROM lookup (when no manual query override is provided and
        //    we have a known ScreenScraper systemeid).
        if req.query_override.is_none() {
            if let Some(sys_id) = systemeid {
                let mut extra = vec![
                    ("systemeid", sys_id.to_string()),
                    ("romnom", req.file_name.clone()),
                    ("romtaille", req.size_bytes.max(0).to_string()),
                    ("romtype", rom_type(&req.file_name).to_string()),
                ];
                if let Some(path) = &req.rom_path {
                    if let Ok(meta) = std::fs::metadata(path) {
                        if meta.len() <= crate::MD5_HASH_LIMIT {
                            if let Some(hashes) = crate::media::file_hashes(path) {
                                extra.push(("crc", hashes.crc32));
                                extra.push(("md5", hashes.md5));
                            }
                        } else {
                            tracing::debug!(
                                size = meta.len(),
                                "skipping hash (file too large for exact match)"
                            );
                        }
                    }
                }
                extra.push(("region", self.region.clone()));
                extra.push(("langue", self.langue.clone()));

                match self.get("jeuInfos.php", &extra).await? {
                    RawResponse::Ok(text) => {
                        if let Some(game) = parse_game_response(&text, &self.region, &self.langue)? {
                            return Ok(Some(game));
                        }
                    }
                    RawResponse::NotFound => {}
                }
            }
        }

        // 2. Fuzzy title search via `jeuRecherche.php`.
        let search_title = req
            .query_override
            .as_deref()
            .filter(|q| !q.trim().is_empty())
            .unwrap_or(&req.display_title);

        tracing::debug!(
            title = %search_title,
            systemeid = ?systemeid,
            "screenscraper: searching by title"
        );
        if let Some((game_id, matched_sys)) = self.search_best(search_title, systemeid).await? {
            let mut extra = vec![
                ("gameid", game_id.to_string()),
                ("region", self.region.clone()),
                ("langue", self.langue.clone()),
            ];
            if let Some(sid) = matched_sys.or(systemeid) {
                extra.push(("systemeid", sid.to_string()));
            }
            match self.get("jeuInfos.php", &extra).await? {
                RawResponse::Ok(text) => {
                    if let Some(game) = parse_game_response(&text, &self.region, &self.langue)? {
                        return Ok(Some(game));
                    }
                }
                RawResponse::NotFound => {}
            }
        }

        Ok(None)
    }

    /// Search games by title; returns `(game_id, systemeid)` of the best match.
    async fn search_best(
        &self,
        title: &str,
        systemeid: Option<i64>,
    ) -> Result<Option<(i64, Option<i64>)>, MetadataError> {
        let cleaned = strip_title_tags(title);
        let q = if cleaned.is_empty() { title.trim() } else { cleaned.as_str() };
        if q.is_empty() {
            return Ok(None);
        }

        let mut extra = vec![
            ("recherche", q.to_string()),
            ("region", self.region.clone()),
            ("langue", self.langue.clone()),
        ];
        if let Some(sid) = systemeid {
            extra.push(("systemeid", sid.to_string()));
        }

        let text = match self.get("jeuRecherche.php", &extra).await? {
            RawResponse::Ok(t) => t,
            RawResponse::NotFound => return Ok(None),
        };
        Ok(parse_search_best(&text, q, systemeid))
    }

    /// Validate credentials against the live API.
    ///
    /// Queries an unknown ROM: real credential problems return 401/403/430 or
    /// French login-error text, whereas HTTP 404 or "ROM non trouvée" confirms
    /// the credentials were accepted.
    pub async fn validate_credentials(&self) -> Result<(), String> {
        let extra = vec![
            ("systemeid", "3".to_string()),
            ("romnom", "kivotos.connection.test".to_string()),
            ("romtaille", "0".to_string()),
            ("region", self.region.clone()),
            ("langue", self.langue.clone()),
        ];
        let text = match self.get("jeuInfos.php", &extra).await {
            Ok(RawResponse::NotFound) => return Ok(()),
            Ok(RawResponse::Ok(t)) => t,
            Err(e) => return Err(e.to_string()),
        };
        let lower = text.to_lowercase();
        for bad in [
            "erreur de login",
            "identifiants developpeur",
            "identifiants développeur",
            "utilisateur inconnu",
            "mot de passe incorrect",
            "blacklist",
            "quota",
            "ferme",
            "fermé",
        ] {
            if lower.contains(bad) {
                return Err(format!(
                    "ScreenScraper rejected credentials: {}",
                    first_line(&text)
                ));
            }
        }
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            for ptr in ["/header/error", "/response/header/error"] {
                if let Some(err) = v.pointer(ptr).and_then(|e| e.as_str()) {
                    let el = err.to_lowercase();
                    if el.contains("login")
                        || el.contains("identifiant")
                        || el.contains("password")
                    {
                        return Err(format!("ScreenScraper rejected credentials: {err}"));
                    }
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

/// Extract the first line of a multi-line response.
fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or(s).trim().to_string()
}

/// Parse an integer ID that ScreenScraper may encode as either `"12345"` or `12345`.
fn parse_i64_flexible(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

/// Extract a string from either a plain JSON string `"Sonic Team"` or a
/// ScreenScraper v2 object `{"id": "12", "text": "Sonic Team"}`.
fn extract_text_field(v: Option<&Value>) -> Option<String> {
    let v = v?;
    if let Some(s) = v.as_str() {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    if let Some(s) = v.get("text").and_then(|x| x.as_str()) {
        let t = s.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    None
}

/// Clean a ScreenScraper media URL (unescaping `&amp;` when present).
fn clean_url(raw: &str) -> String {
    raw.trim().replace("&amp;", "&")
}

/// Parse `jeuRecherche.php` JSON and return `(game_id, systemeid)` of the best
/// matching game. Supports both the real v2 `response.jeux: [...]` array and
/// the legacy `response.jeux.jeu` shape.
fn parse_search_best(text: &str, query: &str, want_sys: Option<i64>) -> Option<(i64, Option<i64>)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let jeux_val = v
        .pointer("/response/jeux")
        .or_else(|| v.get("jeux"))?;

    let arr: Vec<&Value> = match jeux_val {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => match o.get("jeu") {
            Some(Value::Array(a)) => a.iter().collect(),
            Some(Value::Object(inner)) => match inner.get("jeu") {
                Some(Value::Array(a)) => a.iter().collect(),
                _ => vec![jeux_val],
            },
            _ => return None,
        },
        _ => return None,
    };

    let mut best: Option<(bool, u32, i64, Option<i64>)> = None;
    for hit in arr {
        let Some(id) = parse_i64_flexible(hit.get("id")).filter(|&i| i > 0) else {
            continue;
        };
        let hit_sys = parse_i64_flexible(hit.pointer("/systeme/id"))
            .or_else(|| parse_i64_flexible(hit.get("systemeid")));
        let sys_matches = match (want_sys, hit_sys) {
            (Some(w), Some(h)) => w == h,
            (None, _) => true,
            _ => false,
        };

        // Score against every localized title in `noms` (plus `nom`).
        let mut max_title_score = 0u32;
        if let Some(noms) = hit.get("noms") {
            if let Some(list) = noms.as_array() {
                for item in list {
                    if let Some(t) = item.get("text").and_then(|x| x.as_str()) {
                        max_title_score = max_title_score.max(title_match_score(query, t));
                    }
                }
            } else if let Some(map) = noms.as_object() {
                for val in map.values() {
                    if let Some(t) = val.as_str() {
                        max_title_score = max_title_score.max(title_match_score(query, t));
                    }
                }
            }
        }
        if let Some(nom) = hit.get("nom").and_then(|x| x.as_str()) {
            max_title_score = max_title_score.max(title_match_score(query, nom));
        }

        let replace = match best {
            None => true,
            Some((best_sys, best_score, _, _)) => {
                (sys_matches, max_title_score) > (best_sys, best_score)
            }
        };
        if replace {
            best = Some((sys_matches, max_title_score, id, hit_sys));
        }
    }

    best.map(|(_, _, id, sys)| (id, sys))
}

/// Parse a `jeuInfos.php` JSON response into a [`ScreenScraperGame`].
///
/// Supports BOTH:
/// - Real ScreenScraper API v2 JSON (`noms`/`synopsis`/`dates`/`genres`/`medias`
///   as arrays of tagged objects, `developpeur`/`editeur`/`joueurs`/`note` as
///   `{"id": ..., "text": ...}`, string or int `id`, top-level `response.jeu`
///   or `jeu`).
/// - Legacy flat-map fixture shapes for backwards compatibility.
fn parse_game_response(
    text: &str,
    region: &str,
    langue: &str,
) -> Result<Option<ScreenScraperGame>, MetadataError> {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => {
            return Err(MetadataError::Provider(format!(
                "screenscraper: {}",
                first_line(text)
            )));
        }
    };
    let jeu = match v
        .pointer("/response/jeu")
        .or_else(|| v.get("jeu"))
        .filter(|j| j.is_object())
    {
        Some(j) => j,
        None => return Ok(None),
    };

    let mut out = ScreenScraperGame::default();
    out.id = parse_i64_flexible(jeu.get("id"));

    let region_pref = [region, "wor", "eu", "us", "ss", "jp"];
    let langue_pref = [langue, "en", "es", "fr"];

    // Title
    out.title = pick_localized(
        jeu.get("noms"),
        "region",
        &[region, langue, "ss", "wor", "eu", "us", "jp"],
        &[
            &format!("nom_{region}"),
            &format!("nom_{langue}"),
            "nom_ss",
            "nom_eu",
            "nom_us",
        ],
    )
    .or_else(|| extract_text_field(jeu.get("nom")));

    // Synopsis
    out.synopsis = pick_localized(
        jeu.get("synopsis"),
        "langue",
        &langue_pref,
        &[&format!("synopsis_{langue}"), "synopsis_en", "synopsis_fr"],
    );

    // Developer / Publisher / Players / Rating
    out.developer = extract_text_field(jeu.get("developpeur"));
    out.publisher = extract_text_field(jeu.get("editeur"));
    out.players = extract_text_field(jeu.get("joueurs"));

    if let Some(note_str) = extract_text_field(jeu.get("note")) {
        out.rating = note_str.parse::<f64>().ok();
    } else if let Some(n) = jeu.get("note").and_then(|v| v.as_f64()) {
        out.rating = Some(n);
    }

    // Release date
    out.release_date = pick_localized(
        jeu.get("dates"),
        "region",
        &region_pref,
        &[
            &format!("date_{region}"),
            "date_wor",
            "date_eu",
            "date_us",
            "date_jp",
        ],
    );

    // Genres
    out.genres = parse_genres(jeu.get("genres"), &langue_pref);

    // Media URLs (supports both v2 array and legacy map)
    if let Some(medias) = jeu.get("medias") {
        if let Some(arr) = medias.as_array() {
            out.cover_url = pick_media_array(
                arr,
                &["box-2D", "box-3D", "support-2D", "mixrbv2", "mixrbv1", "ss"],
                &region_pref,
            );
            out.logo_url = pick_media_array(
                arr,
                &["wheel-hd", "wheel", "wheel-carbon", "wheel-steel"],
                &region_pref,
            );
            out.background_url = pick_media_array(
                arr,
                &["fanart", "screenmarquee", "ss", "sstitle"],
                &region_pref,
            );
        } else if medias.is_object() {
            // Legacy map shape.
            if let Some(boxes) = medias.get("media_boitiers_2d").and_then(|m| m.as_object()) {
                out.cover_url = pick_map_value(
                    boxes,
                    &[
                        &format!("media_boitier_2d_{region}"),
                        "media_boitier_2d_wor",
                        "media_boitier_2d_eu",
                        "media_boitier_2d_us",
                    ],
                )
                .map(|u| clean_url(&u));
            }
            if out.cover_url.is_none() {
                if let Some(supports) = medias.get("media_supports_2d").and_then(|m| m.as_object()) {
                    out.cover_url = pick_map_value(
                        supports,
                        &[
                            &format!("media_support_2d_{region}"),
                            "media_support_2d_wor",
                            "media_support_2d_eu",
                        ],
                    )
                    .map(|u| clean_url(&u));
                }
            }
            if let Some(wheels) = medias.get("media_wheels").and_then(|m| m.as_object()) {
                out.logo_url = pick_map_value(
                    wheels,
                    &[
                        &format!("media_wheel_{region}"),
                        "media_wheel_wor",
                        "media_wheel_eu",
                        "media_wheel_us",
                    ],
                )
                .map(|u| clean_url(&u));
            }
            out.background_url = medias
                .get("media_fanart")
                .and_then(|v| v.as_str())
                .map(clean_url)
                .or_else(|| {
                    medias
                        .get("media_screenshot")
                        .and_then(|v| v.as_str())
                        .map(clean_url)
                });
        }
    }

    Ok(Some(out))
}

/// Pick a localized string from either a ScreenScraper v2 array of
/// `[{tag_key: "eu", "text": "..."}]` or a legacy flat map `{"nom_eu": "..."}`.
fn pick_localized(
    field: Option<&Value>,
    tag_key: &str,
    tag_prefs: &[&str],
    legacy_keys: &[&str],
) -> Option<String> {
    let field = field?;
    if let Some(arr) = field.as_array() {
        for pref in tag_prefs {
            for entry in arr {
                let tag = entry.get(tag_key).and_then(|x| x.as_str()).unwrap_or("");
                if tag.eq_ignore_ascii_case(pref) {
                    if let Some(text) = entry.get("text").and_then(|x| x.as_str()) {
                        let t = text.trim();
                        if !t.is_empty() {
                            return Some(t.to_string());
                        }
                    }
                }
            }
        }
        // Fallback: first non-empty text entry.
        for entry in arr {
            if let Some(text) = entry.get("text").and_then(|x| x.as_str()) {
                let t = text.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
        return None;
    }

    if let Some(map) = field.as_object() {
        if let Some(v) = pick_map_value(map, legacy_keys) {
            return Some(v);
        }
        for val in map.values() {
            if let Some(s) = val.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
    }
    None
}

/// Parse `genres` from either v2 array (`[{"noms": [{"langue": "es", "text": "..."}]}]`)
/// or legacy map (`{"genres_es": [{"genre_es": "..."}]}`).
fn parse_genres(field: Option<&Value>, langue_pref: &[&str]) -> Option<String> {
    let field = field?;
    let mut names: Vec<String> = Vec::new();

    if let Some(arr) = field.as_array() {
        for g in arr {
            if let Some(name) = pick_localized(g.get("noms"), "langue", langue_pref, &[]) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    } else if let Some(obj) = field.as_object() {
        for lang in langue_pref {
            let arr_key = format!("genres_{lang}");
            let item_key = format!("genre_{lang}");
            if let Some(arr) = obj.get(&arr_key).and_then(|x| x.as_array()) {
                for g in arr {
                    if let Some(name) = g.get(&item_key).and_then(|x| x.as_str()) {
                        let t = name.trim();
                        if !t.is_empty() && !names.iter().any(|n| n == t) {
                            names.push(t.to_string());
                        }
                    }
                }
                if !names.is_empty() {
                    break;
                }
            }
        }
    }

    (!names.is_empty()).then(|| names.join(", "))
}

/// Pick the best media URL from ScreenScraper v2's `medias` array, checking
/// media types in priority order and regions in preference order.
fn pick_media_array(
    arr: &[Value],
    type_priority: &[&str],
    region_prefs: &[&str],
) -> Option<String> {
    for want_type in type_priority {
        let matching: Vec<&Value> = arr
            .iter()
            .filter(|m| {
                m.get("type")
                    .and_then(|t| t.as_str())
                    .is_some_and(|t| t.eq_ignore_ascii_case(want_type))
            })
            .filter(|m| {
                m.get("url")
                    .and_then(|u| u.as_str())
                    .is_some_and(|u| !u.trim().is_empty())
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        // Try regions in preference order.
        for pref in region_prefs {
            if let Some(m) = matching.iter().find(|m| {
                m.get("region")
                    .and_then(|r| r.as_str())
                    .is_some_and(|r| r.eq_ignore_ascii_case(pref))
            }) {
                return m.get("url").and_then(|u| u.as_str()).map(clean_url);
            }
        }
        // Any region (or regionless media like fanart/ss).
        return matching[0].get("url").and_then(|u| u.as_str()).map(clean_url);
    }
    None
}

/// Pick the first non-empty string value from a map by candidate keys.
fn pick_map_value(map: &serde_json::Map<String, Value>, candidates: &[&str]) -> Option<String> {
    for c in candidates {
        if let Some(v) = map.get(*c).and_then(|x| x.as_str()) {
            let t = v.trim();
            if !t.is_empty() {
                return Some(t.to_string());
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
    fn parses_real_v2_array_game_response() {
        let json = r#"{
            "header": {"APIversion": "2.16", "success": "true"},
            "response": {
                "jeu": {
                    "id": "25",
                    "noms": [
                        {"region": "jp", "text": "Pocket Monsters Emerald"},
                        {"region": "eu", "text": "Pokémon Emerald Version"}
                    ],
                    "editeur": {"id": "3", "text": "Nintendo"},
                    "developpeur": {"id": "77", "text": "Game Freak"},
                    "joueurs": {"text": "1-4"},
                    "note": {"text": "18"},
                    "synopsis": [
                        {"langue": "en", "text": "English synopsis"},
                        {"langue": "es", "text": "Sinopsis en español"}
                    ],
                    "dates": [
                        {"region": "jp", "text": "2004-09-16"},
                        {"region": "eu", "text": "2005-10-21"}
                    ],
                    "genres": [
                        {"id": "76", "noms": [{"langue": "es", "text": "Rol"}, {"langue": "en", "text": "Role playing games"}]}
                    ],
                    "medias": [
                        {"type": "box-2D", "region": "us", "url": "https://www.screenscraper.fr/image.php?orig=1&amp;gameid=25&amp;media=box-2D&amp;region=us", "format": "png"},
                        {"type": "box-2D", "region": "eu", "url": "https://www.screenscraper.fr/image.php?orig=1&amp;gameid=25&amp;media=box-2D&amp;region=eu", "format": "png"},
                        {"type": "wheel-hd", "region": "wor", "url": "https://www.screenscraper.fr/wheel-hd.png", "format": "png"},
                        {"type": "fanart", "url": "https://www.screenscraper.fr/fanart.jpg", "format": "jpg"}
                    ]
                }
            }
        }"#;
        let g = parse_game_response(json, "eu", "es").unwrap().unwrap();
        assert_eq!(g.id, Some(25));
        assert_eq!(g.title.as_deref(), Some("Pokémon Emerald Version"));
        assert_eq!(g.developer.as_deref(), Some("Game Freak"));
        assert_eq!(g.publisher.as_deref(), Some("Nintendo"));
        assert_eq!(g.players.as_deref(), Some("1-4"));
        assert_eq!(g.rating, Some(18.0));
        assert_eq!(g.synopsis.as_deref(), Some("Sinopsis en español"));
        assert_eq!(g.release_date.as_deref(), Some("2005-10-21"));
        assert_eq!(g.genres.as_deref(), Some("Rol"));
        assert_eq!(
            g.cover_url.as_deref(),
            Some("https://www.screenscraper.fr/image.php?orig=1&gameid=25&media=box-2D&region=eu")
        );
        assert_eq!(
            g.logo_url.as_deref(),
            Some("https://www.screenscraper.fr/wheel-hd.png")
        );
        assert_eq!(
            g.background_url.as_deref(),
            Some("https://www.screenscraper.fr/fanart.jpg")
        );
    }

    #[test]
    fn parses_search_v2_array_and_ranks_best_match() {
        let json = r#"{
            "response": {
                "jeux": [
                    {
                        "id": "999",
                        "systeme": {"id": "15"},
                        "noms": [{"region": "eu", "text": "Pokemon Mystery Dungeon"}]
                    },
                    {
                        "id": "25",
                        "systeme": {"id": "12"},
                        "noms": [{"region": "eu", "text": "Pokémon Emerald"}]
                    }
                ]
            }
        }"#;
        let best = parse_search_best(json, "Pokemon Emerald", Some(12));
        assert_eq!(best, Some((25, Some(12))));
    }

    #[test]
    fn parses_legacy_map_game_response() {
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
        let err = parse_game_response(
            "Erreur de login : Verifier vos identifiants developpeur !",
            "eu",
            "es",
        );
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
        let g = parse_game_response(json, "eu", "es").unwrap().unwrap();
        assert_eq!(g.title.as_deref(), Some("Zelda"));
        assert_eq!(g.synopsis.as_deref(), Some("desc"));
        assert_eq!(g.release_date.as_deref(), Some("1986-01-01"));
    }
}
