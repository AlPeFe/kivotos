//! kivotos-server: HTTP server (axum) that exposes the catalog API and serves
//! ROM files plus the embedded Web UI.

pub mod discovery;
pub mod routes;

use std::net::SocketAddr;

use anyhow::Result;
use axum::Router;
use tokio::net::TcpListener;

pub use routes::AppError;

/// Shared server state.
#[derive(Clone)]
pub struct AppState {
    pub db: std::sync::Arc<kivotos_core::db::Database>,
    pub cfg: kivotos_core::Config,
    /// Directory where scraped media (covers, heroes, logos) are cached,
    /// served back under `/media/*`.
    pub media_dir: std::path::PathBuf,
}

impl AppState {
    pub fn new(db: std::sync::Arc<kivotos_core::db::Database>, cfg: kivotos_core::Config) -> Self {
        let media_dir = cfg.data_dir.join("media");
        Self { db, cfg, media_dir }
    }
}

/// Build the axum router with all routes wired up. The router requires
/// `ConnectInfo<SocketAddr>` to be available (needed by session + admin
/// routes), so callers MUST use [`axum::serve`] with `into_make_service_with_connect_info`.
pub fn build_router(state: AppState) -> Router {
    routes::build_router(state)
}

/// Bind the TCP listener and serve until the process exits.
pub async fn serve(state: AppState, addr: SocketAddr) -> Result<()> {
    let listener = TcpListener::bind(addr).await?;
    let local_port = listener.local_addr().map(|a| a.port()).unwrap_or(addr.port());
    discovery::spawn_discovery(state.db.clone(), local_port);
    let router = build_router(state);
    tracing::info!(%addr, "kivotos server listening");
    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}
