//! Headless kivotos server binary (no tao/wry desktop shell).
//!
//! Boots the same axum server + LAN discovery (mDNS + UDP 7301) for systems
//! without a desktop session / webkit2gtk.
//!
//! Env: KIVOTOS_PORT (default 7300), KIVOTOS_DATA_DIR, KIVOTOS_LOG,
//!      KIVOTOS_ADMIN_TOKEN.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use anyhow::{Context, Result};
use kivotos_core::{Config, db::Database, logging};
use kivotos_server::AppState;

fn main() -> Result<()> {
    let cfg = Config::from_env().context("loading config")?;
    logging::init(&cfg.log_level);

    let db = Arc::new(Database::open(&cfg.db_path()).context("opening database")?);
    let state = AppState::new(db, cfg.clone());
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), cfg.port);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building tokio runtime")?;

    rt.block_on(async move {
        tracing::info!(%addr, data_dir = %cfg.data_dir.display(), "kivotos headless server starting");
        kivotos_server::serve(state, addr).await
    })
}
