//! SteamGridDB API v2 client.
//!
//! Docs: https://www.steamgriddb.com/api/v2
//!
//! Requires a personal API key (Account → Preferences → API), sent as a Bearer
//! token. Used for high-resolution artwork: portrait grids (covers, e.g.
//! 600x900), wide heroes (banners, e.g. 1920x620), and transparent logos.

use serde_json::Value;

use crate::MetadataError;
use crate::media::{normalize_title, strip_title_tags, title_match_score};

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

/// One search candidate returned by SteamGridDB autocomplete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SgdbGame {
    pub id: i64,
    pub name: Option<String>,
    pub verified: bool,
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
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(serde_json::json!({ "success": true, "data": [] }));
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

    /// Search for games by name, returning ranked matches.
    pub async fn search_games(&self, term: &str) -> Result<Vec<SgdbGame>, MetadataError> {
        let cleaned = strip_title_tags(term);
        let query = if cleaned.is_empty() { term.trim() } else { cleaned.as_str() };
        if query.is_empty() {
            return Ok(Vec::new());
        }

        let url = format!("{API_BASE}/search/autocomplete/{}", urlencode(query));
        let v = self.get_json(&url).await?;
        Ok(parse_autocomplete(&v, query))
    }

    /// Search for the single best game match, trying cleaned fallback queries
    /// when the initial lookup returns no hits.
    pub async fn search_game(&self, term: &str) -> Result<Option<SgdbGame>, MetadataError> {
        let candidates = fallback_queries(term);
        for q in candidates {
            let hits = self.search_games(&q).await?;
            if let Some(best) = hits.into_iter().next() {
                return Ok(Some(best));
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
        self.scrape_by_id(game.id, game.name).await
    }

    /// Fetch grid, hero, and logo artwork for a known SteamGridDB `game_id`.
    pub async fn scrape_by_id(
        &self,
        game_id: i64,
        title: Option<String>,
    ) -> Result<SteamGridDbArt, MetadataError> {
        let mut art = SteamGridDbArt {
            game_id: Some(game_id),
            title,
            ..Default::default()
        };

        // 1. Grids (covers): try standard portrait 600x900 first, then other
        //    portrait dimensions, then unfiltered static grids.
        let grid_urls = [
            format!(
                "{API_BASE}/grids/game/{game_id}?dimensions=600x900&mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false"
            ),
            format!(
                "{API_BASE}/grids/game/{game_id}?dimensions=600x900,342x482,660x930&mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false"
            ),
            format!(
                "{API_BASE}/grids/game/{game_id}?mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false"
            ),
        ];
        for url in &grid_urls {
            if let Ok(v) = self.get_json(url).await {
                if let Some(best) = best_grid_asset(&v) {
                    art.grid_url = Some(best);
                    break;
                }
            }
        }

        // 2. Heroes (wide horizontal banners: 1920x620, 3840x1240, 1600x650, ...).
        //    Do NOT pass grid dimensions like 460x215 here.
        let hero_url = format!(
            "{API_BASE}/heroes/game/{game_id}?mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false"
        );
        if let Ok(v) = self.get_json(&hero_url).await {
            art.hero_url = best_asset(&v);
        }

        // 3. Logos (transparent game title logos — no fixed dimensions filter).
        let logo_url = format!(
            "{API_BASE}/logos/game/{game_id}?mimes=image/png,image/jpeg,image/webp&types=static&nsfw=false&humor=false"
        );
        if let Ok(v) = self.get_json(&logo_url).await {
            art.logo_url = best_asset(&v);
        }

        Ok(art)
    }

    /// Validate the API key. `search/autocomplete` returns 401 for bad keys.
    pub async fn validate_key(&self) -> Result<(), String> {
        let url = format!("{API_BASE}/search/autocomplete/{}", urlencode("Mario"));
        match self.get_json(&url).await {
            Ok(_) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Generate a small ordered list of increasingly clean search queries.
fn fallback_queries(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push_unique = |s: String| {
        let t = s.trim().to_string();
        if !t.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            out.push(t);
        }
    };

    let stripped = strip_title_tags(raw);
    push_unique(stripped.clone());

    let folded = normalize_title(&stripped);
    push_unique(folded.clone());

    // Strip subtitle after " - " or ": " if long enough.
    for sep in [" - ", ": "] {
        if let Some((head, _)) = stripped.split_once(sep) {
            if head.trim().len() >= 4 {
                push_unique(head.trim().to_string());
            }
        }
    }

    out
}

/// Parse `/search/autocomplete/{term}` JSON response and rank results by title
/// similarity (with `verified` tie-breaker).
///
/// SteamGridDB API v2 returns:
/// `{"success": true, "data": [{"id": 2254, "name": "Half-Life 2", "verified": true}]}`
/// We also gracefully accept an inner `entry.data` wrapper if ever encountered.
fn parse_autocomplete(v: &Value, query: &str) -> Vec<SgdbGame> {
    let Some(data) = v.get("data").and_then(|d| d.as_array()) else {
        return Vec::new();
    };

    let mut games: Vec<(u32, bool, usize, SgdbGame)> = Vec::new();
    for (idx, entry) in data.iter().enumerate() {
        let obj = entry.get("data").filter(|d| d.is_object()).unwrap_or(entry);
        let id = obj
            .get("id")
            .and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok())));
        let Some(id) = id.filter(|&i| i > 0) else {
            continue;
        };
        let name = obj
            .get("name")
            .and_then(|n| n.as_str())
            .map(String::from);
        let verified = obj
            .get("verified")
            .and_then(|b| b.as_bool())
            .unwrap_or(false);
        let score = name
            .as_deref()
            .map(|n| title_match_score(query, n))
            .unwrap_or(0);
        games.push((score, verified, idx, SgdbGame { id, name, verified }));
    }

    games.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    games.into_iter().map(|(_, _, _, g)| g).collect()
}

/// Pick the best grid asset: strongly prefer portrait covers (`height > width`),
/// then highest community score.
fn best_grid_asset(v: &Value) -> Option<String> {
    let data = v.get("data").and_then(|d| d.as_array())?;
    let mut best: Option<(bool, i64, String)> = None;
    for item in data {
        let Some(url) = item.get("url").and_then(|u| u.as_str()) else {
            continue;
        };
        if url.is_empty() {
            continue;
        }
        let score = item.get("score").and_then(|s| s.as_i64()).unwrap_or(0);
        let w = item.get("width").and_then(|x| x.as_i64()).unwrap_or(0);
        let h = item.get("height").and_then(|x| x.as_i64()).unwrap_or(0);
        let is_portrait = h > w && w > 0;
        let replace = match &best {
            None => true,
            Some((best_portrait, best_score, _)) => {
                (is_portrait, score) > (*best_portrait, *best_score)
            }
        };
        if replace {
            best = Some((is_portrait, score, url.to_string()));
        }
    }
    best.map(|(_, _, url)| url)
}

/// Pick the best (highest-scored) asset URL from a heroes/logos response.
fn best_asset(v: &Value) -> Option<String> {
    let data = v.get("data").and_then(|d| d.as_array())?;
    let mut best: Option<(i64, String)> = None;
    for item in data {
        let score = item.get("score").and_then(|s| s.as_i64()).unwrap_or(0);
        if let Some(url) = item.get("url").and_then(|u| u.as_str()) {
            if !url.is_empty() && best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, url.to_string()));
            }
        }
    }
    best.map(|(_, url)| url)
}

fn urlencode(s: &str) -> String {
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
    fn parse_autocomplete_real_v2_response() {
        let v: Value = serde_json::json!({
            "success": true,
            "data": [
                {"id": 100, "name": "Pokémon Emerald Kaizo", "types": [], "verified": false},
                {"id": 5066, "name": "Pokémon Emerald", "types": ["steam"], "verified": true}
            ]
        });
        let hits = parse_autocomplete(&v, "Pokemon Emerald");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].id, 5066);
        assert_eq!(hits[0].name.as_deref(), Some("Pokémon Emerald"));
        assert!(hits[0].verified);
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
    fn best_grid_prefers_portrait_over_landscape() {
        let v: Value = serde_json::json!({
            "success": true,
            "data": [
                {"id": 1, "score": 200, "width": 920, "height": 430, "url": "https://x/wide.png"},
                {"id": 2, "score": 15, "width": 600, "height": 900, "url": "https://x/portrait.png"}
            ]
        });
        assert_eq!(best_grid_asset(&v).as_deref(), Some("https://x/portrait.png"));
    }

    #[test]
    fn best_asset_none_on_empty() {
        let v: Value = serde_json::json!({"data": []});
        assert_eq!(best_asset(&v), None);
    }
}
