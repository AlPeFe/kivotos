//! kivotos-metadata: metadata + media enrichment for the ROM vault.
//!
//! Thin async clients for two providers:
//! - **ScreenScraper** (`screenscraper` module): rich per-ROM metadata and
//!   media (2D/3D boxes, screenshots, wheels, fanart). Requires developer
//!   credentials (`devid`/`devpassword`) and optionally a user account
//!   (`ssid`/`sspassword`) for higher rate limits.
//! - **SteamGridDB** (`steamgriddb` module): Steam-style artwork (portrait
//!   grids, wide heroes, transparent logos) via a personal API key.
//!
//! [`MetadataService::scrape`] combines both providers into one
//! [`ScrapedGame`] result, and [`media`] provides streaming CRC32 + MD5 file
//! hashing plus image downloading.

pub mod media;
pub mod screenscraper;
pub mod steamgriddb;
pub mod systemeid;

use std::path::PathBuf;

use thiserror::Error;

/// Error type for all metadata operations.
#[derive(Debug, Error)]
pub enum MetadataError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("provider error: {0}")]
    Provider(String),
    #[error("not configured: {0}")]
    NotConfigured(String),
    #[error("no result: {0}")]
    NoResult(String),
}

/// Provider credentials + preferences, resolved from kivotos settings.
#[derive(Debug, Clone, Default)]
pub struct ProviderSettings {
    pub ss_devid: Option<String>,
    pub ss_devpassword: Option<String>,
    pub ss_ssid: Option<String>,
    pub ss_sspassword: Option<String>,
    pub ss_region: String,
    pub ss_langue: String,
    pub sgdb_api_key: Option<String>,
    /// Preferred artwork source when both providers return images:
    /// `"screenscraper"` (default) or `"steamgriddb"`.
    pub artwork_preference: String,
    /// Maximum ROM size in bytes for CRC32/MD5 hashing (`0` disables hashing).
    pub hash_limit_bytes: Option<u64>,
}

impl ProviderSettings {
    pub fn screenscraper_configured(&self) -> bool {
        self.ss_devid.as_deref().is_some_and(|s| !s.is_empty())
            && self
                .ss_devpassword
                .as_deref()
                .is_some_and(|s| !s.is_empty())
    }

    pub fn steamgriddb_configured(&self) -> bool {
        self.sgdb_api_key
            .as_deref()
            .is_some_and(|s| !s.is_empty())
    }
}

/// Everything needed to scrape a single ROM file.
#[derive(Debug, Clone)]
pub struct ScrapeRequest {
    /// On-disk ROM filename (e.g. `Pokemon Emerald.gba`) used as `romnom`.
    pub file_name: String,
    /// File size in bytes (`romtaille`).
    pub size_bytes: i64,
    /// Cleaned display title (used for title fallback & SteamGridDB search).
    pub display_title: String,
    /// Platform key, e.g. `nintendo-game-boy-advance`.
    pub platform_key: String,
    /// Absolute path to the ROM file. When present and under
    /// [`MD5_HASH_LIMIT`], CRC32 + MD5 are computed for exact ScreenScraper match.
    pub rom_path: Option<PathBuf>,
    /// Optional user-provided search query override (skips exact ROM hash match
    /// and searches both providers by this string).
    pub query_override: Option<String>,
}

/// Files larger than this are not hashed before scraping (too slow for
/// multi-GB disc images; ScreenScraper still matches by name + size).
pub const MD5_HASH_LIMIT: u64 = 512 * 1024 * 1024;

/// Aggregated scrape result from both providers.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ScrapedGame {
    pub screenscraper_id: Option<i64>,
    pub sgdb_id: Option<i64>,
    pub title: Option<String>,
    pub synopsis: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genres: Option<String>,
    pub release_date: Option<String>,
    pub rating: Option<f64>,
    pub players: Option<String>,
    /// Remote cover URL (box art / portrait grid). Downloaded and stored locally by the server.
    pub cover_url: Option<String>,
    /// Remote background URL (fanart / hero).
    pub background_url: Option<String>,
    /// Remote logo URL (wheel / transparent logo).
    pub logo_url: Option<String>,
}

impl ScrapedGame {
    /// True when at least one provider produced a hit.
    pub fn is_empty(&self) -> bool {
        self.screenscraper_id.is_none()
            && self.sgdb_id.is_none()
            && self.cover_url.is_none()
            && self.background_url.is_none()
            && self.logo_url.is_none()
    }
}

/// Combined scraping service.
#[derive(Debug, Clone)]
pub struct MetadataService {
    http: reqwest::Client,
}

impl Default for MetadataService {
    fn default() -> Self {
        Self::new()
    }
}

impl MetadataService {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("kivotos/0.4 (ROM vault metadata client)")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("build reqwest client");
        Self { http }
    }

    /// Borrow the underlying shared HTTP client (useful for media downloads).
    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    /// Scrape a ROM with every configured provider and merge the results.
    ///
    /// ScreenScraper fills textual metadata + box/fanart/wheel media;
    /// SteamGridDB fills portrait grid / hero / logo artwork (and uses
    /// ScreenScraper's canonical title when available for sharper matches).
    /// Provider failures are logged and do not abort the other provider unless
    /// every configured provider errors out.
    pub async fn scrape(
        &self,
        settings: &ProviderSettings,
        req: &ScrapeRequest,
    ) -> Result<ScrapedGame, MetadataError> {
        if !settings.screenscraper_configured() && !settings.steamgriddb_configured() {
            return Err(MetadataError::NotConfigured(
                "configure ScreenScraper or SteamGridDB in Settings first".into(),
            ));
        }

        let mut out = ScrapedGame::default();
        let mut last_err: Option<MetadataError> = None;

        if settings.screenscraper_configured() {
            let ss = screenscraper::ScreenScraperClient::new(
                &self.http,
                settings.ss_devid.clone().unwrap_or_default(),
                settings.ss_devpassword.clone().unwrap_or_default(),
                settings.ss_ssid.clone(),
                settings.ss_sspassword.clone(),
                &settings.ss_region,
                &settings.ss_langue,
            );
            match ss.game_infos(req).await {
                Ok(Some(game)) => {
                    out.screenscraper_id = game.id;
                    out.title = out.title.or(game.title);
                    out.synopsis = game.synopsis;
                    out.developer = game.developer;
                    out.publisher = game.publisher;
                    out.genres = game.genres;
                    out.release_date = game.release_date;
                    out.rating = game.rating;
                    out.players = game.players;
                    out.cover_url = game.cover_url;
                    out.background_url = game.background_url;
                    out.logo_url = game.logo_url;
                }
                Ok(None) => {
                    tracing::debug!(title = %req.display_title, "screenscraper: no match");
                }
                Err(e) => {
                    tracing::warn!(title = %req.display_title, error = %e, "screenscraper scrape failed");
                    last_err = Some(e);
                }
            }
        }

        if settings.steamgriddb_configured() {
            let key = settings.sgdb_api_key.clone().unwrap_or_default();
            let sg = steamgriddb::SteamGridDbClient::new(&self.http, &key);

            // Prefer explicit query override; otherwise try ScreenScraper's
            // canonical title first (if found), falling back to display_title.
            let mut sgdb_queries: Vec<String> = Vec::new();
            if let Some(q) = req.query_override.as_deref().filter(|s| !s.trim().is_empty()) {
                sgdb_queries.push(q.trim().to_string());
            } else {
                if let Some(ss_title) = out.title.as_deref() {
                    let clean = media::strip_title_tags(ss_title);
                    if !clean.is_empty() {
                        sgdb_queries.push(clean);
                    }
                }
                if !sgdb_queries
                    .iter()
                    .any(|q| q.eq_ignore_ascii_case(&req.display_title))
                {
                    sgdb_queries.push(req.display_title.clone());
                }
            }

            for query in sgdb_queries {
                match sg.scrape(&query).await {
                    Ok(art) => {
                        let prefer_sgdb = settings
                            .artwork_preference
                            .eq_ignore_ascii_case("steamgriddb");
                        out.sgdb_id = art.game_id;
                        if out.title.is_none() {
                            out.title = art.title;
                        }
                        if art.grid_url.is_some() && (prefer_sgdb || out.cover_url.is_none()) {
                            out.cover_url = art.grid_url;
                        }
                        if art.hero_url.is_some() && (prefer_sgdb || out.background_url.is_none()) {
                            out.background_url = art.hero_url;
                        }
                        if art.logo_url.is_some() && (prefer_sgdb || out.logo_url.is_none()) {
                            out.logo_url = art.logo_url;
                        }
                        break;
                    }
                    Err(MetadataError::NoResult(_)) => {
                        tracing::debug!(query = %query, "steamgriddb: no match");
                    }
                    Err(e) => {
                        tracing::warn!(query = %query, error = %e, "steamgriddb scrape failed");
                        last_err = Some(e);
                        break;
                    }
                }
            }
        }

        if out.is_empty() {
            if let Some(err) = last_err {
                return Err(err);
            }
        }

        Ok(out)
    }

    /// Validate ScreenScraper credentials against the live API.
    pub async fn test_screenscraper(&self, settings: &ProviderSettings) -> Result<(), String> {
        if !settings.screenscraper_configured() {
            return Err("ScreenScraper devid/devpassword not set".into());
        }
        let ss = screenscraper::ScreenScraperClient::new(
            &self.http,
            settings.ss_devid.clone().unwrap_or_default(),
            settings.ss_devpassword.clone().unwrap_or_default(),
            settings.ss_ssid.clone(),
            settings.ss_sspassword.clone(),
            &settings.ss_region,
            &settings.ss_langue,
        );
        ss.validate_credentials().await
    }

    /// Validate the SteamGridDB API key against the live API.
    pub async fn test_steamgriddb(&self, settings: &ProviderSettings) -> Result<(), String> {
        if !settings.steamgriddb_configured() {
            return Err("SteamGridDB API key not set".into());
        }
        let sg = steamgriddb::SteamGridDbClient::new(
            &self.http,
            &settings.sgdb_api_key.clone().unwrap_or_default(),
        );
        sg.validate_key().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_flags() {
        let mut s = ProviderSettings::default();
        assert!(!s.screenscraper_configured());
        assert!(!s.steamgriddb_configured());
        s.ss_devid = Some("d".into());
        s.ss_devpassword = Some("p".into());
        assert!(s.screenscraper_configured());
        s.sgdb_api_key = Some("k".into());
        assert!(s.steamgriddb_configured());
        // blank values are not "configured"
        s.ss_devpassword = Some("".into());
        assert!(!s.screenscraper_configured());
    }

    #[test]
    fn empty_scrape_has_no_ids() {
        let g = ScrapedGame::default();
        assert!(g.is_empty());
        let mut g2 = ScrapedGame::default();
        g2.sgdb_id = Some(1);
        assert!(!g2.is_empty());
    }
}
