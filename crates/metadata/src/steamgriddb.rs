//! SteamGridDB API v2 client.
//!
//! Docs: https://www.steamgriddb.com/api/v2
//!
//! Requires a personal API key (Account → API Preferences), sent as a Bearer
//! token. Used for Steam-style artwork: grids (covers, 600x900), heroes
//! (wide banners, 460x215) and logos.

use serde_json::Value;

use crate::MetadataError;

const API_BASE: &str = "https://www.steamgriddb.com/api/v2";

/// Scraped artwork for one game.
#[derive(Debug, Clone, Default)]
pub struct SteamGridDbArt {
    pub game_id: Option<i64>,
    pub title: Option<String>,
    pub grid_url: Option<String>,
    pub hero_url: Option<String>,
    pub logo_url: Option<String>,
}

/// SteamGridDB API client.
#[derive(Debug, Clone)]
pub struct SteamGridDbClient {
    http: reqwest::Client,
    api_key: String,
}

impl SteamGridDbClient {
    pub fn new(http: &reqwest::Client, api_key: &str) -> Self {
        Self {
            http: http.clone(),
            api_key: api_key.to_string(),
        }
    }

    fn authed(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        req.bearer_auth(&self.api_key)
    }

    async fn get_json(&self, url: &str) -> Result<Value, MetadataError> {
        let resp = self.authed(self.http.get(url)).send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(MetadataError::Provider(
                "SteamGridDB rejected the API key (401)".into(),
            ));
        }
        if !status.is_success() {
            return Err(MetadataError::Provider(format!(
                "steamgriddb http {status}: {}",
                text.lines().next().unwrap_or(&text).trim()
            )));
        }
        serde_json::from_str(&text)
            .map_err(|e| MetadataError::Provider(format!("steamgriddb bad json: {e}")))
    }

    /// Search for a game by name, returning the best match.
    pub async fn search_game(&self, term: &str) -> Result<Option<SgdbGame>, MetadataError> {
        let url = format!("{API_BASE}/search/autocomplete/{}", urlencode(term));
        let v = self.get_json(&url).await?;
        let data = v
            .get("data")
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        // Each entry is {"success": true, "data": {"id": N, "name": "..."}}
        for entry in data {
            if let Some(inner) = entry.get("data") {
                if let Some(id) = inner.get("id").and_then(|x| x.as_i64()) {
                    let name = inner
                        .get("name")
                        .and_then(|n| n.as_str())
                        .map(String::from);
                    if id > 0 {
                        return Ok(Some(SgdbGame { id, name }));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Scrape artwork for a title: search, then fetch grid/hero/logo.
    pub async fn scrape(&self, title: &str) -> Result<SteamGridDbArt, MetadataError> {
        let Some(game) = self.search_game(title).await? else {
            return Err(MetadataError::NoResult(format!(
                "steamgriddb: no game found for '{title}'"
            )));
        };

        let mut art = SteamGridDbArt {
            game_id: Some(game.id),
            title: game.name,
            ..Default::default()
        };

        // Grids: portrait covers (600x900), static only, no nsfw/humor.
        let url = format!(
            "{API_BASE}/grids/game/{}?dimensions=600x900&mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false",
            game.id
        );
        if let Ok(v) = self.get_json(&url).await {
            art.grid_url = best_asset(&v);
        }

        // Heroes: 460x215 banners.
        let url = format!(
            "{API_BASE}/heroes/game/{}?dimensions=460x215&mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false",
            game.id
        );
        if let Ok(v) = self.get_json(&url).await {
            art.hero_url = best_asset(&v);
        }

        // Logos: 460x215 transparent logos.
        let url = format!(
            "{API_BASE}/logos/game/{}?dimensions=460x215&mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false",
            game.id
        );
        if let Ok(v) = self.get_json(&url).await {
            art.logo_url = best_asset(&v);
        }

        Ok(art)
    }

    /// Validate the API key. `search/autocomplete` returns 401 for bad keys.
    pub async fn validate_key(&self) -> Result<(), String> {
        let url = format!("{API_BASE}/search/autocomplete/{}", urlencode("test"));
        match self.get_json(&url).await {
            Ok(_) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

struct SgdbGame {
    id: i64,
    name: Option<String>,
}

/// Pick the best (highest-scored) asset URL from a grids/heroes/logos response.
fn best_asset(v: &Value) -> Option<String> {
    let data = v.get("data").and_then(|d| d.as_array())?;
    let mut best: Option<(i64, String)> = None;
    for item in data {
        let score = item.get("score").and_then(|s| s.as_i64()).unwrap_or(0);
        if let Some(url) = item.get("url").and_then(|u| u.as_str()) {
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, url.to_string()));
            }
        }
    }
    best.map(|(_, url)| url)
}

fn urlencode(s: &str) -> String {
    // Percent-encode everything except unreserved chars; reqwest would do
    // this anyway, but autocomplete paths with spaces break otherwise.
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urlencode_handles_spaces_and_unicode() {
        assert_eq!(urlencode("Sonic 2"), "Sonic%202");
        assert_eq!(urlencode("Pokémon"), "Pok%C3%A9mon");
        assert_eq!(urlencode("A-B_c.d~"), "A-B_c.d~");
    }

    #[test]
    fn best_asset_picks_highest_score() {
        let v: Value = serde_json::json!({
            "success": true,
            "data": [
                {"id": 1, "score": 5, "url": "https://x/low.png"},
                {"id": 2, "score": 100, "url": "https://x/high.png"},
                {"id": 3, "score": 50, "url": "https://x/mid.png"}
            ]
        });
        assert_eq!(best_asset(&v).as_deref(), Some("https://x/high.png"));
    }

    #[test]
    fn best_asset_none_on_empty() {
        let v: Value = serde_json::json!({"data": []});
        assert_eq!(best_asset(&v), None);
    }
}
