//! Metadata & settings routes.
//!
//! Admin (loopback or admin token):
//! - `GET /api/settings`             – read provider configuration
//! - `PUT /api/settings`             – update provider configuration
//! - `POST /api/settings/test`       – validate credentials against the live API
//! - `POST /api/games/{id}/scrape`   – scrape a single game (ScreenScraper + SteamGridDB)
//! - `DELETE /api/games/{id}/metadata` – clear cached metadata + media for a game
//! - `POST /api/scrape-all`          – scrape games lacking metadata (or all with `force: true`)
//!
//! Public:
//! - `GET /api/metadata/stats`       – aggregate game/mod/metadata counts
//! - `GET /media/{game_id}/{file}`   – serve cached media (covers, heroes, logos)

use std::collections::HashMap;
use std::net::SocketAddr;

use axum::{
    Json,
    Router,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use kivotos_core::db;
use kivotos_core::db::games::KindFilter;
use kivotos_core::db::metadata::MetadataStats;
use kivotos_core::domain::GameMetadata;
use kivotos_metadata::{MD5_HASH_LIMIT, MetadataService, ProviderSettings, ScrapeRequest};

use crate::AppState;
use crate::routes::AppError;
use crate::routes::session::require_admin;

/// Build the admin-only metadata & settings sub-router.
pub fn admin_router() -> Router<AppState> {
    Router::new()
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/settings/test", post(test_settings))
        .route("/api/system/info", get(get_system_info))
        .route("/api/metadata/cache", delete(clear_metadata_cache))
        .route("/api/games/{id}/scrape", post(scrape_game))
        .route("/api/games/{id}/metadata", delete(delete_metadata))
        .route("/api/scrape-all", post(scrape_all))
}

// ---------------------------------------------------------------------------
// Stats (public / vault-auth protected)
// ---------------------------------------------------------------------------

pub(crate) async fn get_metadata_stats(
    State(state): State<AppState>,
) -> Result<Json<MetadataStats>, AppError> {
    let stats = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::metadata::stats(&db)
    })
    .await??;
    Ok(Json(stats))
}

#[derive(Serialize)]
pub struct SystemInfoDto {
    pub port: u16,
    pub data_dir: String,
    pub db_path: String,
    pub media_dir: String,
    pub log_level: String,
    pub mcp_endpoint: String,
    pub admin_token_from_env: bool,
    pub sources_count: i64,
    pub games_count: i64,
    pub mods_count: i64,
    pub scraped_count: i64,
    pub with_cover_count: i64,
}

async fn get_system_info(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<SystemInfoDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let (sources_count, stats) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let sources = db::sources::list(&db)?.len() as i64;
            let stats = db::metadata::stats(&db)?;
            Ok::<_, anyhow::Error>((sources, stats))
        }
    })
    .await??;

    Ok(Json(SystemInfoDto {
        port: state.cfg.port,
        data_dir: state.cfg.data_dir.to_string_lossy().to_string(),
        db_path: state.cfg.db_path().to_string_lossy().to_string(),
        media_dir: state.media_dir.to_string_lossy().to_string(),
        log_level: state.cfg.log_level.clone(),
        mcp_endpoint: format!("http://127.0.0.1:{}/mcp", state.cfg.port),
        admin_token_from_env: state.cfg.admin_token.is_some(),
        sources_count,
        games_count: stats.total_games,
        mods_count: stats.total_mods,
        scraped_count: stats.scraped,
        with_cover_count: stats.with_cover,
    }))
}

async fn clear_metadata_cache(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let cleared = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::metadata::delete_all(&db)
    })
    .await??;

    if state.media_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&state.media_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let _ = std::fs::remove_dir_all(p);
                } else {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }

    Ok(Json(serde_json::json!({ "cleared": cleared })))
}

// ---------------------------------------------------------------------------
// Settings (admin)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct SettingsDto {
    pub screenscraper_devid: Option<String>,
    pub screenscraper_devpassword: Option<String>,
    pub screenscraper_ssid: Option<String>,
    pub screenscraper_sspassword: Option<String>,
    pub screenscraper_region: String,
    pub screenscraper_langue: String,
    pub steamgriddb_api_key: Option<String>,
    pub artwork_preference: String,
    pub auto_scrape_on_scan: bool,
    pub md5_hash_limit_mb: u64,
    pub mods_auto_detect: bool,
    pub mods_auto_link: bool,
    pub mods_folder_keywords: String,
    pub show_pokemon_collection: bool,
    pub default_view_mode: String,
    pub vault_id: String,
    pub vault_name: String,
    pub tailscale_url: Option<String>,
    pub public_url: Option<String>,
    pub access_password_set: bool,
    pub require_auth_on_lan: bool,
    pub admin_token_set: bool,
    pub admin_token_from_env: bool,
    pub admin_token: Option<String>,
}

async fn get_settings(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<SettingsDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let (all, vault_id) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let vid = crate::discovery::ensure_vault_id(&db);
            let map = db::settings::get_all(&db)?;
            Ok::<_, anyhow::Error>((map, vid))
        }
    })
    .await??;

    let g = |k: &str| all.get(k).cloned().filter(|v| !v.is_empty());
    let gd = |k: &str, def: &str| g(k).unwrap_or_else(|| def.to_string());
    let gb = |k: &str, def: bool| db::settings::parse_bool(all.get(k).map(|s| s.as_str()), def);
    let admin_token = g(crate::routes::session::ADMIN_TOKEN_SETTING_KEY);
    let md5_hash_limit_mb = all
        .get(db::settings::keys::MD5_HASH_LIMIT_MB)
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|v| v.min(8192))
        .unwrap_or(512);
    let artwork_preference = match gd(db::settings::keys::ARTWORK_PREFERENCE, "screenscraper")
        .to_ascii_lowercase()
        .as_str()
    {
        "steamgriddb" => "steamgriddb".to_string(),
        _ => "screenscraper".to_string(),
    };
    let default_view_mode = match gd(db::settings::keys::DEFAULT_VIEW_MODE, "grid")
        .to_ascii_lowercase()
        .as_str()
    {
        "list" => "list".to_string(),
        _ => "grid".to_string(),
    };

    Ok(Json(SettingsDto {
        screenscraper_devid: g(db::settings::keys::SS_DEVID),
        screenscraper_devpassword: g(db::settings::keys::SS_DEVPASSWORD),
        screenscraper_ssid: g(db::settings::keys::SS_SSID),
        screenscraper_sspassword: g(db::settings::keys::SS_SSPASSWORD),
        screenscraper_region: gd(db::settings::keys::SS_REGION, "eu"),
        screenscraper_langue: gd(db::settings::keys::SS_LANGUE, "es"),
        steamgriddb_api_key: g(db::settings::keys::SGDB_API_KEY),
        artwork_preference,
        auto_scrape_on_scan: gb(db::settings::keys::AUTO_SCRAPE_ON_SCAN, false),
        md5_hash_limit_mb,
        mods_auto_detect: gb(db::settings::keys::MODS_AUTO_DETECT, true),
        mods_auto_link: gb(db::settings::keys::MODS_AUTO_LINK, true),
        mods_folder_keywords: all
            .get(db::settings::keys::MODS_FOLDER_KEYWORDS)
            .cloned()
            .unwrap_or_default(),
        show_pokemon_collection: gb(db::settings::keys::SHOW_POKEMON_COLLECTION, true),
        default_view_mode,
        vault_id,
        vault_name: gd(db::settings::keys::VAULT_NAME, "kivotos"),
        tailscale_url: g(db::settings::keys::VAULT_TAILSCALE_URL),
        public_url: g(db::settings::keys::VAULT_PUBLIC_URL),
        access_password_set: g(db::settings::keys::AUTH_PASSWORD_HASH).is_some(),
        require_auth_on_lan: gb(db::settings::keys::AUTH_REQUIRE_ON_LAN, false),
        admin_token_set: admin_token.is_some() || state.cfg.admin_token.is_some(),
        admin_token_from_env: state.cfg.admin_token.is_some(),
        admin_token,
    }))
}

/// Accepted settings keys (whitelist) → storage key.
pub(crate) fn known_keys() -> &'static [(&'static str, &'static str)] {
    &[
        ("screenscraper_devid", db::settings::keys::SS_DEVID),
        ("screenscraper_devpassword", db::settings::keys::SS_DEVPASSWORD),
        ("screenscraper_ssid", db::settings::keys::SS_SSID),
        ("screenscraper_sspassword", db::settings::keys::SS_SSPASSWORD),
        ("screenscraper_region", db::settings::keys::SS_REGION),
        ("screenscraper_langue", db::settings::keys::SS_LANGUE),
        ("steamgriddb_api_key", db::settings::keys::SGDB_API_KEY),
        ("artwork_preference", db::settings::keys::ARTWORK_PREFERENCE),
        ("auto_scrape_on_scan", db::settings::keys::AUTO_SCRAPE_ON_SCAN),
        ("md5_hash_limit_mb", db::settings::keys::MD5_HASH_LIMIT_MB),
        ("mods_auto_detect", db::settings::keys::MODS_AUTO_DETECT),
        ("mods_auto_link", db::settings::keys::MODS_AUTO_LINK),
        ("mods_folder_keywords", db::settings::keys::MODS_FOLDER_KEYWORDS),
        ("show_pokemon_collection", db::settings::keys::SHOW_POKEMON_COLLECTION),
        ("default_view_mode", db::settings::keys::DEFAULT_VIEW_MODE),
        ("vault_name", db::settings::keys::VAULT_NAME),
        ("tailscale_url", db::settings::keys::VAULT_TAILSCALE_URL),
        ("public_url", db::settings::keys::VAULT_PUBLIC_URL),
        ("require_auth_on_lan", db::settings::keys::AUTH_REQUIRE_ON_LAN),
        ("admin_token", crate::routes::session::ADMIN_TOKEN_SETTING_KEY),
    ]
}

#[derive(Deserialize)]
pub struct PutSettingsBody {
    #[serde(flatten)]
    pub values: HashMap<String, serde_json::Value>,
}

fn json_value_to_setting_string(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Null => Some(String::new()),
        _ => None,
    }
}

async fn put_settings(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<PutSettingsBody>,
) -> Result<Json<SettingsDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;

    let mut owned: Vec<(String, String)> = Vec::new();
    for (field, storage_key) in known_keys() {
        if let Some(v) = body.values.get(*field) {
            if let Some(s) = json_value_to_setting_string(v) {
                owned.push(((*storage_key).to_string(), s));
            }
        }
    }

    // Handle optional `access_password` field: non-empty hashes & stores; empty clears.
    let mut password_changed = false;
    if let Some(raw_pw) = body.values.get("access_password") {
        if let Some(pw) = json_value_to_setting_string(raw_pw) {
            let trimmed = pw.trim();
            if trimmed.is_empty() {
                owned.push((db::settings::keys::AUTH_PASSWORD_HASH.to_string(), String::new()));
            } else {
                owned.push((
                    db::settings::keys::AUTH_PASSWORD_HASH.to_string(),
                    crate::routes::auth::hash_password(trimmed),
                ));
            }
            password_changed = true;
        }
    }

    if owned.is_empty() {
        return Err(AppError::bad_request("no recognized settings provided"));
    }

    tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let refs: Vec<(&str, &str)> =
                owned.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            db::settings::set_many(&db, &refs)?;
            if password_changed {
                let _ = db::tokens::revoke_all(&db);
            }
            Ok::<(), anyhow::Error>(())
        }
    })
    .await??;

    get_settings(State(state), ConnectInfo(addr), headers).await
}

#[derive(Deserialize, Default)]
pub struct TestSettingsBody {
    /// `screenscraper` or `steamgriddb`; when omitted, test everything configured.
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Serialize)]
pub struct TestResultDto {
    pub provider: String,
    pub ok: bool,
    pub message: String,
}

async fn test_settings(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Option<Json<TestSettingsBody>>,
) -> Result<Json<Vec<TestResultDto>>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let body = body.map(|Json(b)| b).unwrap_or_default();

    let all = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::settings::get_all(&db)
    })
    .await??;
    let settings = provider_settings_from(&all);

    let service = MetadataService::new();
    let mut results = Vec::new();

    let want = body.provider.as_deref().unwrap_or("all");
    if want == "all" || want == "screenscraper" {
        let message = match service.test_screenscraper(&settings).await {
            Ok(()) => String::new(),
            Err(e) => e,
        };
        results.push(TestResultDto {
            provider: "screenscraper".into(),
            ok: message.is_empty(),
            message,
        });
    }
    if want == "all" || want == "steamgriddb" {
        let message = match service.test_steamgriddb(&settings).await {
            Ok(()) => String::new(),
            Err(e) => e,
        };
        results.push(TestResultDto {
            provider: "steamgriddb".into(),
            ok: message.is_empty(),
            message,
        });
    }

    Ok(Json(results))
}

// ---------------------------------------------------------------------------
// Scraping
// ---------------------------------------------------------------------------

/// Build `ProviderSettings` from the settings table.
fn provider_settings_from(all: &HashMap<String, String>) -> ProviderSettings {
    let g = |k: &str| all.get(k).cloned().filter(|v| !v.is_empty());
    let hash_limit_bytes = all
        .get(db::settings::keys::MD5_HASH_LIMIT_MB)
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|mb| mb.min(8192) * 1024 * 1024);
    ProviderSettings {
        ss_devid: g(db::settings::keys::SS_DEVID),
        ss_devpassword: g(db::settings::keys::SS_DEVPASSWORD),
        ss_ssid: g(db::settings::keys::SS_SSID),
        ss_sspassword: g(db::settings::keys::SS_SSPASSWORD),
        ss_region: g(db::settings::keys::SS_REGION).unwrap_or_else(|| "eu".into()),
        ss_langue: g(db::settings::keys::SS_LANGUE).unwrap_or_else(|| "es".into()),
        sgdb_api_key: g(db::settings::keys::SGDB_API_KEY),
        artwork_preference: g(db::settings::keys::ARTWORK_PREFERENCE)
            .unwrap_or_else(|| "screenscraper".into()),
        hash_limit_bytes,
    }
}

/// Spawn a background scrape of missing base games after a scan if
/// `metadata.auto_scrape_on_scan` is enabled and at least one provider is set.
pub(crate) fn spawn_auto_scrape_if_enabled(state: AppState) {
    tokio::spawn(async move {
        let all = match tokio::task::spawn_blocking({
            let db = state.db.clone();
            move || db::settings::get_all(&db)
        })
        .await
        {
            Ok(Ok(map)) => map,
            _ => return,
        };
        if !db::settings::parse_bool(
            all.get(db::settings::keys::AUTO_SCRAPE_ON_SCAN)
                .map(|s| s.as_str()),
            false,
        ) {
            return;
        }
        let settings = provider_settings_from(&all);
        if !settings.screenscraper_configured() && !settings.steamgriddb_configured() {
            return;
        }

        let mut targets: Vec<i64> = Vec::new();
        let mut page = 1i64;
        loop {
            let Ok(Ok((games, total))) = tokio::task::spawn_blocking({
                let db = state.db.clone();
                move || {
                    db::games::list_filtered(
                        &db,
                        None,
                        KindFilter::GamesOnly,
                        None,
                        None,
                        page,
                        500,
                    )
                }
            })
            .await
            else {
                break;
            };
            if games.is_empty() {
                break;
            }
            let ids: Vec<i64> = games.iter().map(|g| g.id).collect();
            let existing = tokio::task::spawn_blocking({
                let db = state.db.clone();
                move || db::metadata::get_many(&db, &ids)
            })
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
            for g in games {
                if !existing.contains_key(&g.id) {
                    targets.push(g.id);
                }
            }
            if page * 500 >= total {
                break;
            }
            page += 1;
        }

        if targets.is_empty() {
            return;
        }
        tracing::info!(count = targets.len(), "auto-scrape on scan starting");
        let service = MetadataService::new();
        for (idx, gid) in targets.into_iter().enumerate() {
            if idx > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            let _ = scrape_game_with_service(&state, &service, gid, None).await;
        }
        tracing::info!("auto-scrape on scan finished");
    });
}

#[derive(Deserialize, Default)]
pub struct ScrapeGameBody {
    /// Optional custom search query to override auto-matching.
    #[serde(default)]
    pub query: Option<String>,
}

#[derive(Serialize)]
pub struct ScrapeResultDto {
    pub game_id: i64,
    pub title: Option<String>,
    pub scraped: bool,
    pub message: String,
    pub metadata: Option<GameMetadata>,
}

/// Download a remote image into `media_dir/{game_id}/{kind}.{ext}` and return
/// the local URL (`/media/{game_id}/{kind}.{ext}`), or `None` on failure.
async fn localize_media(
    http: &reqwest::Client,
    media_dir: &std::path::Path,
    game_id: i64,
    kind: &str,
    url: &str,
) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    let resp = match http.get(url).send().await {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            tracing::warn!(game_id, kind, status = %r.status(), url, "media download failed");
            return None;
        }
        Err(e) => {
            tracing::warn!(game_id, kind, error = %e, url, "media download error");
            return None;
        }
    };
    let ext = kivotos_metadata::media::ext_for_content_type(
        resp.headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
    );
    let bytes = match resp.bytes().await {
        Ok(b) if !b.is_empty() => b,
        _ => return None,
    };
    let dir = media_dir.join(game_id.to_string());
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }
    // Remove stale files of the same kind (e.g. cover.jpg when replacing with cover.png).
    for old_ext in ["png", "jpg", "webp", "gif"] {
        let old = dir.join(format!("{kind}.{old_ext}"));
        if old.exists() {
            let _ = std::fs::remove_file(old);
        }
    }
    let dest = dir.join(format!("{kind}.{ext}"));
    if std::fs::write(&dest, &bytes).is_err() {
        return None;
    }
    Some(format!("/media/{game_id}/{kind}.{ext}"))
}

async fn scrape_game(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: Option<Json<ScrapeGameBody>>,
) -> Result<Json<ScrapeResultDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let query_override = body
        .and_then(|Json(b)| b.query)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    // Return 404 if game does not exist.
    let exists = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::games::get(&db, id)
    })
    .await??
    .is_some();
    if !exists {
        return Err(AppError::not_found(format!("game {id} not found")));
    }

    let service = MetadataService::new();
    let res = scrape_game_with_service(&state, &service, id, query_override).await;
    Ok(Json(res))
}

async fn delete_metadata(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::metadata::delete(&db, id)
    })
    .await??;
    let dir = state.media_dir.join(id.to_string());
    if dir.exists() {
        let _ = std::fs::remove_dir_all(dir);
    }
    Ok(Json(serde_json::json!({ "deleted": id })))
}

#[derive(Deserialize, Default)]
pub struct ScrapeAllBody {
    /// Maximum games to scrape in this run (default: no limit).
    #[serde(default)]
    pub limit: Option<usize>,
    /// When true, also re-scrape games that already have metadata.
    #[serde(default)]
    pub force: bool,
    /// Optional platform key filter (e.g. `nintendo-game-boy-advance`).
    #[serde(default)]
    pub platform: Option<String>,
}

#[derive(Serialize)]
pub struct ScrapeAllResultDto {
    pub attempted: usize,
    pub scraped: usize,
    pub failed: usize,
    pub results: Vec<ScrapeResultDto>,
}

async fn scrape_all(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Option<Json<ScrapeAllBody>>,
) -> Result<Json<ScrapeAllResultDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let body = body.map(|Json(b)| b).unwrap_or_default();
    let limit = body.limit.unwrap_or(usize::MAX).max(1);
    let force = body.force;

    let platform_id = match body.platform.as_deref().filter(|s| !s.is_empty()) {
        Some(key) => {
            let k = key.to_string();
            let k_err = k.clone();
            let db = state.db.clone();
            let id = tokio::task::spawn_blocking(move || db::platforms::id_by_key(&db, &k))
                .await??
                .ok_or_else(|| AppError::not_found(format!("unknown platform: {k_err}")))?;
            Some(id)
        }
        None => None,
    };

    // Collect candidate base games to scrape (500/page, batch-checking metadata).
    let mut targets: Vec<i64> = Vec::new();
    let mut page = 1i64;
    loop {
        let (games, total) = tokio::task::spawn_blocking({
            let db = state.db.clone();
            move || {
                db::games::list_filtered(
                    &db,
                    platform_id,
                    KindFilter::GamesOnly,
                    None,
                    None,
                    page,
                    500,
                )
            }
        })
        .await??;
        let has_more = !games.is_empty();
        if force {
            for g in games {
                targets.push(g.id);
                if targets.len() >= limit {
                    break;
                }
            }
        } else {
            let ids: Vec<i64> = games.iter().map(|g| g.id).collect();
            let existing = tokio::task::spawn_blocking({
                let db = state.db.clone();
                move || db::metadata::get_many(&db, &ids)
            })
            .await??;
            for g in games {
                if !existing.contains_key(&g.id) {
                    targets.push(g.id);
                    if targets.len() >= limit {
                        break;
                    }
                }
            }
        }
        if targets.len() >= limit || !has_more || page * 500 >= total {
            break;
        }
        page += 1;
    }

    let service = MetadataService::new();
    let mut results = Vec::with_capacity(targets.len());
    let mut scraped = 0usize;
    let mut failed = 0usize;
    for (idx, gid) in targets.into_iter().enumerate() {
        if idx > 0 {
            // Polite pacing for ScreenScraper / SteamGridDB rate limits.
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
        let res = scrape_game_with_service(&state, &service, gid, None).await;
        if res.scraped {
            scraped += 1;
        } else {
            failed += 1;
        }
        results.push(res);
    }

    Ok(Json(ScrapeAllResultDto {
        attempted: results.len(),
        scraped,
        failed,
        results,
    }))
}

/// Shared single-game scrape entrypoint (used by MCP and HTTP routes).
pub(crate) async fn scrape_game_inner(state: &AppState, id: i64) -> ScrapeResultDto {
    let service = MetadataService::new();
    scrape_game_with_service(state, &service, id, None).await
}

async fn scrape_game_with_service(
    state: &AppState,
    service: &MetadataService,
    id: i64,
    query_override: Option<String>,
) -> ScrapeResultDto {
    let game = match tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::games::get(&db, id)
    })
    .await
    {
        Ok(Ok(Some(g))) => g,
        _ => {
            return ScrapeResultDto {
                game_id: id,
                title: None,
                scraped: false,
                message: "game not found".into(),
                metadata: None,
            }
        }
    };

    let (source, platform) = match tokio::task::spawn_blocking({
        let db = state.db.clone();
        let sid = game.source_id;
        let pid = game.effective_platform_id();
        move || {
            let source = db::sources::get(&db, sid)?;
            let platform = db::platforms::get(&db, pid)?;
            Ok::<_, anyhow::Error>((source, platform))
        }
    })
    .await
    {
        Ok(Ok((Some(s), p))) => (s, p),
        _ => {
            return ScrapeResultDto {
                game_id: id,
                title: None,
                scraped: false,
                message: "source missing".into(),
                metadata: None,
            }
        }
    };

    let rom_path = source.path.join(&game.relative_path);
    let platform_key = platform.map(|p| p.key).unwrap_or_default();

    let all = match tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::settings::get_all(&db)
    })
    .await
    {
        Ok(Ok(a)) => a,
        _ => HashMap::new(),
    };
    let settings = provider_settings_from(&all);

    let hash_limit = settings.hash_limit_bytes.unwrap_or(MD5_HASH_LIMIT);
    let req = ScrapeRequest {
        file_name: game.file_name.clone(),
        size_bytes: game.size_bytes,
        display_title: game.display_title.clone(),
        platform_key,
        rom_path: (hash_limit > 0 && game.size_bytes.max(0) as u64 <= hash_limit)
            .then_some(rom_path),
        query_override,
    };

    let scraped = match service.scrape(&settings, &req).await {
        Ok(s) => s,
        Err(e) => {
            return ScrapeResultDto {
                game_id: id,
                title: None,
                scraped: false,
                message: e.to_string(),
                metadata: None,
            }
        }
    };

    if scraped.is_empty() {
        return ScrapeResultDto {
            game_id: id,
            title: None,
            scraped: false,
            message: "no match from any provider".into(),
            metadata: None,
        };
    }

    let http = service.http();
    let media_dir = state.media_dir.clone();
    let cover_url = if let Some(u) = &scraped.cover_url {
        localize_media(http, &media_dir, id, "cover", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };
    let background_url = if let Some(u) = &scraped.background_url {
        localize_media(http, &media_dir, id, "background", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };
    let logo_url = if let Some(u) = &scraped.logo_url {
        localize_media(http, &media_dir, id, "logo", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };

    let meta = GameMetadata {
        game_id: id,
        screenscraper_id: scraped.screenscraper_id,
        sgdb_id: scraped.sgdb_id,
        title: scraped.title,
        synopsis: scraped.synopsis,
        developer: scraped.developer,
        publisher: scraped.publisher,
        genres: scraped.genres,
        release_date: scraped.release_date,
        rating: scraped.rating,
        players: scraped.players,
        cover_url,
        background_url,
        logo_url,
        scraped_at: OffsetDateTime::now_utc(),
    };

    let meta_for_response = meta.clone();
    let saved = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::metadata::upsert(&db, &meta)
    })
    .await;

    match saved {
        Ok(Ok(())) => ScrapeResultDto {
            game_id: id,
            title: meta_for_response.title.clone(),
            scraped: true,
            message: "ok".into(),
            metadata: Some(meta_for_response),
        },
        _ => ScrapeResultDto {
            game_id: id,
            title: None,
            scraped: false,
            message: "db save failed".into(),
            metadata: None,
        },
    }
}

// ---------------------------------------------------------------------------
// Media serving
// ---------------------------------------------------------------------------

pub(crate) async fn serve_media(
    State(state): State<AppState>,
    Path((game_id, file)): Path<(i64, String)>,
) -> Response {
    // Guard against path traversal: only a bare file name is allowed.
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        return (StatusCode::BAD_REQUEST, "bad media file").into_response();
    }
    let path = state.media_dir.join(game_id.to_string()).join(&file);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => return (StatusCode::NOT_FOUND, "media not found").into_response(),
    };
    let mime = mime_guess::from_path(&file).first_or_octet_stream();
    let mut resp = Response::new(axum::body::Body::from(bytes));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_str(mime.as_ref()).unwrap(),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}
