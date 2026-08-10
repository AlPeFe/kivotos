//! Metadata & settings routes.
//!
//! Admin (loopback or admin token):
//! - `GET /api/settings`             – read provider configuration
//! - `PUT /api/settings`             – update provider configuration
//! - `POST /api/settings/test`       – validate credentials against the live API
//! - `POST /api/games/{id}/scrape`   – scrape a single game (ScreenScraper + SteamGridDB)
//! - `POST /api/scrape-all`          – scrape every game that lacks metadata
//!
//! Public:
//! - `GET /media/{game_id}/{file}`   – serve cached media (covers, heroes, logos)

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use kivotos_core::db;
use kivotos_core::domain::GameMetadata;
use kivotos_metadata::{MD5_HASH_LIMIT, MetadataService, ProviderSettings, ScrapeRequest};

use crate::AppState;
use crate::routes::AppError;
use crate::routes::session::require_admin;

/// Build the metadata sub-router (mounted under the app router).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/settings/test", axum::routing::post(test_settings))
        .route("/api/games/{id}/scrape", axum::routing::post(scrape_game))
        .route("/api/scrape-all", axum::routing::post(scrape_all))
        .route("/media/{game_id}/{file}", get(serve_media))
}

// ---------------------------------------------------------------------------
// Settings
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
    pub admin_token_set: bool,
    pub admin_token: Option<String>,
}

async fn get_settings(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<SettingsDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let all = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::settings::get_all(&db)
    })
    .await??;

    let g = |k: &str| all.get(k).cloned().filter(|v| !v.is_empty());
    let gd = |k: &str, def: &str| g(k).unwrap_or_else(|| def.to_string());
    let admin_token = g(crate::routes::session::ADMIN_TOKEN_SETTING_KEY);

    Ok(Json(SettingsDto {
        screenscraper_devid: g(db::settings::keys::SS_DEVID),
        screenscraper_devpassword: g(db::settings::keys::SS_DEVPASSWORD),
        screenscraper_ssid: g(db::settings::keys::SS_SSID),
        screenscraper_sspassword: g(db::settings::keys::SS_SSPASSWORD),
        screenscraper_region: gd(db::settings::keys::SS_REGION, "eu"),
        screenscraper_langue: gd(db::settings::keys::SS_LANGUE, "es"),
        steamgriddb_api_key: g(db::settings::keys::SGDB_API_KEY),
        admin_token_set: admin_token.is_some(),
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
        ("admin_token", crate::routes::session::ADMIN_TOKEN_SETTING_KEY),
    ]
}

#[derive(Deserialize)]
pub struct PutSettingsBody {
    #[serde(flatten)]
    pub values: HashMap<String, String>,
}

async fn put_settings(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<PutSettingsBody>,
) -> Result<Json<SettingsDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;

    let mut entries: Vec<(&str, &str)> = Vec::new();
    for (field, storage_key) in known_keys() {
        if let Some(v) = body.values.get(*field) {
            entries.push((storage_key, v));
        }
    }
    if entries.is_empty() {
        return Err(AppError::bad_request("no recognized settings provided"));
    }

    tokio::task::spawn_blocking({
        let db = state.db.clone();
        let owned: Vec<(String, String)> = entries
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move || {
            let refs: Vec<(&str, &str)> =
                owned.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            db::settings::set_many(&db, &refs)
        }
    })
    .await??;

    get_settings(State(state), ConnectInfo(addr), headers).await
}

#[derive(Deserialize)]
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
    Json(body): Json<TestSettingsBody>,
) -> Result<Json<Vec<TestResultDto>>, AppError> {
    require_admin(&state, &addr, &headers).await?;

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
    ProviderSettings {
        ss_devid: g(db::settings::keys::SS_DEVID),
        ss_devpassword: g(db::settings::keys::SS_DEVPASSWORD),
        ss_ssid: g(db::settings::keys::SS_SSID),
        ss_sspassword: g(db::settings::keys::SS_SSPASSWORD),
        ss_region: g(db::settings::keys::SS_REGION).unwrap_or_else(|| "eu".into()),
        ss_langue: g(db::settings::keys::SS_LANGUE).unwrap_or_else(|| "es".into()),
        sgdb_api_key: g(db::settings::keys::SGDB_API_KEY),
    }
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
        _ => return None,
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
    let dest = dir.join(format!("{kind}.{ext}"));
    if std::fs::create_dir_all(&dir).is_err() {
        return None;
    }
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
) -> Result<Json<ScrapeResultDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;

    let game = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::games::get(&db, id)
    })
    .await??
    .ok_or_else(|| AppError::not_found(format!("game {id} not found")))?;

    let (source, platform) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        let sid = game.source_id;
        let pid = game.effective_platform_id();
        move || {
            let source = db::sources::get(&db, sid)?
                .ok_or_else(|| anyhow::anyhow!("source {sid} missing"))?;
            let platform = db::platforms::get(&db, pid)?;
            Ok::<_, anyhow::Error>((source, platform))
        }
    })
    .await??;

    let rom_path = source.path.join(&game.relative_path);
    let platform_key = platform.map(|p| p.key).unwrap_or_default();

    let all = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::settings::get_all(&db)
    })
    .await??;
    let settings = provider_settings_from(&all);

    let service = MetadataService::new();
    let req = ScrapeRequest {
        file_name: game.file_name.clone(),
        size_bytes: game.size_bytes,
        display_title: game.display_title.clone(),
        platform_key: platform_key.clone(),
        rom_path: (game.size_bytes as u64 <= MD5_HASH_LIMIT).then_some(rom_path),
    };

    let scraped = match service.scrape(&settings, &req).await {
        Ok(s) => s,
        Err(e) => {
            return Ok(Json(ScrapeResultDto {
                game_id: id,
                title: None,
                scraped: false,
                message: e.to_string(),
                metadata: None,
            }));
        }
    };

    if scraped.is_empty() {
        return Ok(Json(ScrapeResultDto {
            game_id: id,
            title: None,
            scraped: false,
            message: "no match from any provider".into(),
            metadata: None,
        }));
    }

    // Localize media so the vault stays self-contained.
    let http = reqwest::Client::new();
    let media_dir = state.media_dir.clone();
    let cover_url = if let Some(u) = &scraped.cover_url {
        localize_media(&http, &media_dir, id, "cover", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };
    let background_url = if let Some(u) = &scraped.background_url {
        localize_media(&http, &media_dir, id, "background", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };
    let logo_url = if let Some(u) = &scraped.logo_url {
        localize_media(&http, &media_dir, id, "logo", u)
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
    tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || db::metadata::upsert(&db, &meta)
    })
    .await??;

    Ok(Json(ScrapeResultDto {
        game_id: id,
        title: meta_for_response.title.clone(),
        scraped: true,
        message: "ok".into(),
        metadata: Some(meta_for_response),
    }))
}

#[derive(Deserialize)]
pub struct ScrapeAllBody {
    /// Maximum games to scrape in this run (default: no limit).
    #[serde(default)]
    pub limit: Option<usize>,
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
    Json(body): Json<ScrapeAllBody>,
) -> Result<Json<ScrapeAllResultDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let limit = body.limit.unwrap_or(usize::MAX).max(1);

    // Collect games that have no metadata yet (batch walk, 500/page).
    let mut missing: Vec<i64> = Vec::new();
    let mut page = 1i64;
    loop {
        let (games, total) = tokio::task::spawn_blocking({
            let db = state.db.clone();
            move || db::games::list_all(&db, None, page, 500)
        })
        .await??;
        let mut has_more = false;
        for g in games {
            has_more = true;
            let db = state.db.clone();
            let gid = g.id;
            let has = tokio::task::spawn_blocking(move || db::metadata::get(&db, gid))
                .await??
                .is_some();
            if !has {
                missing.push(gid);
                if missing.len() >= limit {
                    break;
                }
            }
        }
        if missing.len() >= limit || !has_more || page * 500 >= total {
            break;
        }
        page += 1;
    }

    let mut results = Vec::with_capacity(missing.len());
    let mut scraped = 0usize;
    let mut failed = 0usize;
    for gid in missing {
        let res = scrape_game_inner(&state, gid).await;
        match &res {
            ScrapeResultDto { scraped: true, .. } => scraped += 1,
            _ => failed += 1,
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

/// Same as `scrape_game` but without the admin/JSON wrapper (used by
/// `scrape_all` after the single admin check, and by the MCP tool).
pub(crate) async fn scrape_game_inner(state: &AppState, id: i64) -> ScrapeResultDto {
    // Reuse the handler body without the axum extractors.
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

    let service = MetadataService::new();
    let req = ScrapeRequest {
        file_name: game.file_name.clone(),
        size_bytes: game.size_bytes,
        display_title: game.display_title.clone(),
        platform_key,
        rom_path: (game.size_bytes as u64 <= MD5_HASH_LIMIT).then_some(rom_path),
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

    let http = reqwest::Client::new();
    let media_dir = state.media_dir.clone();
    let cover_url = if let Some(u) = &scraped.cover_url {
        localize_media(&http, &media_dir, id, "cover", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };
    let background_url = if let Some(u) = &scraped.background_url {
        localize_media(&http, &media_dir, id, "background", u)
            .await
            .or_else(|| Some(u.clone()))
    } else {
        None
    };
    let logo_url = if let Some(u) = &scraped.logo_url {
        localize_media(&http, &media_dir, id, "logo", u)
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

async fn serve_media(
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
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, header::HeaderValue::from_str(mime.as_ref()).unwrap());
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("public, max-age=86400"),
    );
    resp
}
