//! Routes namespace.

pub mod admin;
pub mod browse;
pub mod download;
pub mod error;
pub mod mcp;
pub mod metadata;
pub mod session;
pub mod static_files;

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
    Router::new()
        // Health / session
        .route("/api/health", get(health))
        .route("/api/openapi.json", get(openapi))
        .route("/api/session", get(session::get_session))
        // Browse (read-only, public)
        .route("/api/platforms", get(browse::list_platforms))
        .route("/api/games", get(browse::list_games))
        .route("/api/games/{id}", get(browse::get_game))
        // ROM download (public, but tracked)
        .route("/api/roms/{id}/download", get(download::download_rom))
        // Admin (loopback or admin token)
        .route("/api/sources", get(admin::list_sources).post(admin::add_source))
        .route("/api/sources/scan-all", post(admin::scan_all_sources))
        .route(
            "/api/sources/{id}",
            axum::routing::delete(admin::delete_source),
        )
        .route("/api/sources/{id}/scan", post(admin::scan_source))
        .route("/api/games/{id}/platform", patch(admin::set_platform_override))
        // Metadata & settings (admin where marked, media is public)
        .merge(metadata::router())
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
            "version": "0.1.0"
        },
        "paths": {
            "/api/health": { "get": { "summary": "Health probe" } },
            "/api/openapi.json": { "get": { "summary": "OpenAPI document" } },
            "/api/session": { "get": { "summary": "Session/admin info" } },
            "/api/platforms": { "get": { "summary": "List platforms with game counts" } },
            "/api/games": { "get": { "summary": "List/search games" } },
            "/api/games/{id}": { "get": { "summary": "Get game by id" } },
            "/api/roms/{id}/download": { "get": { "summary": "Download ROM (range supported)" } },
            "/api/sources": {
                "get": { "summary": "List sources (admin only)" },
                "post": { "summary": "Add source (admin only)" }
            },
            "/api/sources/{id}": { "delete": { "summary": "Delete source (admin only)" } },
            "/api/sources/{id}/scan": { "post": { "summary": "Scan one source (admin only)" } },
            "/api/sources/scan-all": { "post": { "summary": "Scan all sources (admin only)" } },
            "/api/games/{id}/platform": { "patch": { "summary": "Set platform override (admin only)" } },
            "/api/settings": {
                "get": { "summary": "Read provider settings (admin only)" },
                "put": { "summary": "Update provider settings (admin only)" }
            },
            "/api/settings/test": { "post": { "summary": "Validate provider credentials (admin only)" } },
            "/api/games/{id}/scrape": { "post": { "summary": "Scrape metadata for a game (admin only)" } },
            "/api/scrape-all": { "post": { "summary": "Scrape all games without metadata (admin only)" } },
            "/media/{game_id}/{file}": { "get": { "summary": "Serve cached media (public)" } }
        }
    }))
}

/// True if the peer address is loopback (`127.0.0.1` / `::1`).
pub(crate) fn is_loopback(addr: &SocketAddr) -> bool {
    addr.ip().is_loopback()
}
