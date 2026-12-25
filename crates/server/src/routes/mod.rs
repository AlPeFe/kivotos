//! Routes namespace.

pub mod admin;
pub mod auth;
pub mod browse;
pub mod download;
pub mod error;
pub mod mcp;
pub mod metadata;
pub mod session;
pub mod static_files;
pub mod sync;

use std::net::SocketAddr;

use axum::{
    Json,
    Router,
    extract::State,
    routing::{get, patch, post},
};
use tower_http::trace::TraceLayer;

pub use error::AppError;

use crate::AppState;

/// Build the full axum router.
pub fn build_router(state: AppState) -> Router {
    // Read-only catalog, download, and media routes — protected by optional
    // vault access password / Bearer token when configured.
    let protected_read = Router::new()
        .route("/api/platforms", get(browse::list_platforms))
        .route("/api/games", get(browse::list_games))
        .route("/api/mods", get(browse::list_mods))
        .route("/api/games/{id}", get(browse::get_game))
        .route("/api/games/{id}/mods", get(browse::list_game_mods))
        .route("/api/roms/{id}/download", get(download::download_rom))
        .route("/api/sync/folders", get(sync::list_sync_folders))
        .route(
            "/api/sync/manifest",
            get(sync::get_sync_manifest).post(sync::post_sync_manifest),
        )
        .route("/api/metadata/stats", get(metadata::get_metadata_stats))
        .route("/media/{game_id}/{file}", get(metadata::serve_media))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::vault_auth_guard,
        ));

    Router::new()
        // Health / session / discovery / auth (always reachable)
        .route("/api/health", get(health))
        .route("/api/openapi.json", get(openapi))
        .route("/api/session", get(session::get_session))
        .merge(auth::public_router())
        // Protected catalog, download & media routes
        .merge(protected_read)
        // Admin (loopback or admin token)
        .route("/api/sources", get(admin::list_sources).post(admin::add_source))
        .route("/api/sources/scan-all", post(admin::scan_all_sources))
        .route(
            "/api/sources/{id}",
            axum::routing::delete(admin::delete_source),
        )
        .route("/api/sources/{id}/scan", post(admin::scan_source))
        .route("/api/games/{id}/platform", patch(admin::set_platform_override))
        .route(
            "/api/games/{id}/classification",
            patch(admin::set_classification),
        )
        .route("/api/mods/relink", post(admin::relink_mods))
        // Metadata & settings admin routes
        .merge(metadata::admin_router())
        // MCP server (loopback or admin token, AI agent integration)
        .merge(mcp::mcp_router(state.db.clone(), state.cfg.clone()))
        // Static UI fallback (catch-all, mounted last)
        .merge(static_files::router())
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}

async fn health(State(_state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn openapi(State(_state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "openapi": "3.0.0",
        "info": {
            "title": "kivotos API",
            "version": "0.6.0"
        },
        "paths": {
            "/api/health": { "get": { "summary": "Health probe" } },
            "/api/openapi.json": { "get": { "summary": "OpenAPI document" } },
            "/api/session": { "get": { "summary": "Session/admin info" } },
            "/api/discovery/info": { "get": { "summary": "Vault identity, endpoints, and auth status" } },
            "/api/discovery/qr": { "get": { "summary": "Android pairing deep-link URI and SVG QR (admin only)" } },
            "/api/auth/status": { "get": { "summary": "Check whether vault auth is required and active" } },
            "/api/auth/login": { "post": { "summary": "Authenticate with vault password and issue Bearer token" } },
            "/api/auth/tokens": { "get": { "summary": "List active client device tokens (admin only)" } },
            "/api/auth/tokens/{id}": { "delete": { "summary": "Revoke a client device token (admin only)" } },
            "/api/platforms": { "get": { "summary": "List platforms with game and mod counts" } },
            "/api/games": { "get": { "summary": "List/search games (supports platform, kind, parent_game_id, q)" } },
            "/api/mods": { "get": { "summary": "List/search mods (ROM hacks, patches, translations)" } },
            "/api/games/{id}": { "get": { "summary": "Get game/mod detail including metadata, parent game, and available mods" } },
            "/api/games/{id}/mods": { "get": { "summary": "List available mods linked to a video game" } },
            "/api/roms/{id}/download": { "get": { "summary": "Download ROM or mod (range supported)" } },
            "/api/sync/folders": { "get": { "summary": "List indexed server folders for optional ROM sync" } },
            "/api/sync/manifest": {
                "get": { "summary": "Build ROM sync manifest via query parameters" },
                "post": { "summary": "Build ROM sync manifest for selected platforms, folders, ROM IDs, or full catalog" }
            },
            "/api/sources": {
                "get": { "summary": "List sources (admin only)" },
                "post": { "summary": "Add source (admin only)" }
            },
            "/api/sources/{id}": { "delete": { "summary": "Delete source (admin only)" } },
            "/api/sources/{id}/scan": { "post": { "summary": "Scan one source (admin only)" } },
            "/api/sources/scan-all": { "post": { "summary": "Scan all sources (admin only)" } },
            "/api/games/{id}/platform": { "patch": { "summary": "Set platform override (admin only)" } },
            "/api/games/{id}/classification": { "patch": { "summary": "Set game/mod classification and parent game link (admin only)" } },
            "/api/mods/relink": { "post": { "summary": "Re-run automatic mod-to-game linking (admin only)" } },
            "/api/settings": {
                "get": { "summary": "Read application and provider settings (admin only)" },
                "put": { "summary": "Update application and provider settings (admin only)" }
            },
            "/api/settings/test": { "post": { "summary": "Validate provider credentials (admin only)" } },
            "/api/system/info": { "get": { "summary": "Read server paths, endpoints, and library diagnostics (admin only)" } },
            "/api/metadata/stats": { "get": { "summary": "Aggregate game, mod, and metadata coverage counts" } },
            "/api/metadata/cache": { "delete": { "summary": "Clear all scraped metadata and cached media files (admin only)" } },
            "/api/games/{id}/scrape": { "post": { "summary": "Scrape metadata for a game (admin only, supports custom query)" } },
            "/api/games/{id}/metadata": { "delete": { "summary": "Clear scraped metadata for a game (admin only)" } },
            "/api/scrape-all": { "post": { "summary": "Scrape games without metadata (admin only, supports limit/force/platform)" } },
            "/media/{game_id}/{file}": { "get": { "summary": "Serve cached media (public)" } }
        }
    }))
}

/// True if the peer address is loopback (`127.0.0.1` / `::1`).
pub(crate) fn is_loopback(addr: &SocketAddr) -> bool {
    addr.ip().is_loopback()
}
