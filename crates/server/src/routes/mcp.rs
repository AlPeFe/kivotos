//! MCP server (Model Context Protocol) integration.
//!
//! Exposes kivotos as an MCP server over Streamable HTTP at `/mcp`, so AI
//! agents (Hermes, Claude Desktop, Cursor, ...) can browse and mutate the
//! library directly: list/create/remove vaults (sources), trigger scans,
//! query games, and reclassify platforms.
//!
//! The endpoint is loopback-only (same policy as the admin HTTP routes):
//! local agents can drive the library, but LAN clients stay read-only.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    Router,
    extract::{ConnectInfo, Request},
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use rmcp::{
    ErrorData,
    handler::server::wrapper::Parameters,
    schemars, tool, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde::Deserialize;

use kivotos_core::db::Database;
use kivotos_core::domain::SourceKind;

use crate::routes::admin;
use crate::routes::is_loopback;

/// JSON-RPC `-32603`-style helper: internal error with a displayable message.
fn internal(e: impl std::fmt::Display) -> ErrorData {
    ErrorData::internal_error(e.to_string(), None)
}

/// Serialize any value to a JSON string for the MCP text result.
fn ok_json<T: serde::Serialize>(v: &T) -> Result<String, ErrorData> {
    serde_json::to_string(v).map_err(|e| internal(e))
}

/// Run a blocking closure on the blocking pool (DB calls + scans).
async fn spawn_db<F, T>(f: F) -> Result<T, ErrorData>
where
    F: FnOnce() -> anyhow::Result<T> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| internal(e))?
        .map_err(|e| internal(e))
}

/// MCP service root: holds the shared catalog database.
#[derive(Clone)]
pub struct KivotosMcp {
    db: Arc<Database>,
}

#[tool_router(server_handler, vis = "pub")]
impl KivotosMcp {
    /// List all vaults (ROM source folders) registered in the library.
    #[tool]
    async fn list_vaults(&self) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let sources = spawn_db(move || kivotos_core::db::sources::list(&db)).await?;
        ok_json(&sources)
    }

    /// Register a new vault (source folder) and return the created source.
    ///
    /// `path` must be an existing absolute directory. `kind` is `local` or
    /// `smb` (default `local`). A duplicate path is rejected.
    #[tool]
    async fn create_vault(
        &self,
        Parameters(req): Parameters<CreateVaultRequest>,
    ) -> Result<String, ErrorData> {
        let kind = SourceKind::parse(req.kind.as_deref().unwrap_or("local"))
            .ok_or_else(|| ErrorData::invalid_params("unknown source kind; use 'local' or 'smb'", None))?;

        let path = admin::normalize_source_path(&req.path);
        if !path.is_absolute() {
            return Err(ErrorData::invalid_params("path must be absolute", None));
        }
        if !path.exists() || !path.is_dir() {
            return Err(ErrorData::invalid_params(
                format!("path does not exist or is not a directory: {}", req.path),
                None,
            ));
        }

        let db = self.db.clone();
        let needle = crate::routes::admin::normalized_for_compare(&path);
        let dup = spawn_db(move || {
            let list = kivotos_core::db::sources::list(&db)?;
            Ok::<bool, anyhow::Error>(list
                .iter()
                .any(|s| crate::routes::admin::normalized_for_compare(&s.path) == needle))
        })
        .await?;
        if dup {
            return Err(ErrorData::invalid_params("source path already added", None));
        }

        let db = self.db.clone();
        let id = spawn_db(move || kivotos_core::db::sources::add(&db, kind, &path, &req.label)).await?;

        let db = self.db.clone();
        let source = spawn_db(move || {
            kivotos_core::db::sources::get(&db, id)?.ok_or_else(|| anyhow::anyhow!("source vanished right after insert"))
        })
        .await?;
        ok_json(&source)
    }

    /// Remove a vault (source) by id. Cascades to all its indexed games.
    #[tool]
    async fn remove_vault(&self, Parameters(req): Parameters<IdRequest>) -> Result<String, ErrorData> {
        let db = self.db.clone();
        spawn_db(move || kivotos_core::db::sources::remove(&db, req.id)).await?;
        ok_json(&serde_json::json!({ "deleted": req.id }))
    }

    /// Scan a single vault (source) by id: index new ROMs, prune missing
    /// files, and report discovered/upserted/removed counts.
    #[tool]
    async fn scan_vault(&self, Parameters(req): Parameters<IdRequest>) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let source = spawn_db(move || {
            kivotos_core::db::sources::get(&db, req.id)?.ok_or_else(|| anyhow::anyhow!("source {} not found", req.id))
        })
        .await?;

        let path_str = source.path.to_string_lossy().to_string();
        let db = self.db.clone();
        let src = source.clone();
        let report = spawn_db(move || kivotos_core::scanner::run_scan(&db, &src)).await?;
        ok_json(&serde_json::json!({
            "source_id": req.id,
            "path": path_str,
            "discovered": report.discovered,
            "upserted": report.upserted,
            "removed": report.removed,
        }))
    }

    /// Scan every registered vault and report per-source results.
    #[tool]
    async fn scan_all_vaults(&self) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let sources = spawn_db(move || kivotos_core::db::sources::list(&db)).await?;

        let mut reports = Vec::with_capacity(sources.len());
        for src in sources {
            let path_str = src.path.to_string_lossy().to_string();
            let db = self.db.clone();
            let src_clone = src.clone();
            let report = spawn_db(move || kivotos_core::scanner::run_scan(&db, &src_clone)).await?;
            reports.push(serde_json::json!({
                "source_id": src.id,
                "path": path_str,
                "discovered": report.discovered,
                "upserted": report.upserted,
                "removed": report.removed,
            }));
        }
        ok_json(&serde_json::json!({ "scans": reports }))
    }

    /// List platforms with their indexed game counts.
    #[tool]
    async fn list_platforms(&self) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let platforms = spawn_db(move || kivotos_core::db::platforms::list_with_counts(&db)).await?;
        ok_json(&platforms)
    }

    /// List games with optional filters: `platform_key` (e.g.
    /// `sony-playstation-2`), `q` (case-insensitive title search), `page`
    /// (1-indexed) and `page_size` (default 50).
    #[tool]
    async fn list_games(&self, Parameters(req): Parameters<ListGamesRequest>) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let page = req.page.unwrap_or(1).max(1);
        let page_size = req.page_size.unwrap_or(50).clamp(1, 500);
        let q = req.q.clone();
        let platform_key = req.platform_key.clone();

        let result = if let Some(key) = platform_key.as_deref().filter(|k| !k.is_empty()) {
            let key_str = key.to_string();
            let key_msg = key_str.clone();
            let db = self.db.clone();
            let platform_id = spawn_db(move || kivotos_core::db::platforms::id_by_key(&db, &key_str))
                .await?
                .ok_or_else(|| {
                    ErrorData::invalid_params(format!("unknown platform key: {key_msg}"), None)
                })?;
            let db = self.db.clone();
            let q = q.clone();
            spawn_db(move || {
                kivotos_core::db::games::list_by_platform(&db, platform_id, q.as_deref(), page, page_size)
            })
            .await?
        } else {
            spawn_db(move || {
                kivotos_core::db::games::list_all(&db, q.as_deref(), page, page_size)
            })
            .await?
        };

        let (items, total) = result;
        ok_json(&serde_json::json!({
            "items": items,
            "total": total,
            "page": page,
            "page_size": page_size,
        }))
    }

    /// Get a single game by id.
    #[tool]
    async fn get_game(&self, Parameters(req): Parameters<IdRequest>) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let game = spawn_db(move || kivotos_core::db::games::get(&db, req.id))
            .await?
            .ok_or_else(|| ErrorData::resource_not_found(format!("game {} not found", req.id), None))?;
        ok_json(&game)
    }

    /// Set (or clear, with `null`) the manual platform override for a game.
    #[tool]
    async fn set_game_platform(
        &self,
        Parameters(req): Parameters<SetPlatformRequest>,
    ) -> Result<String, ErrorData> {
        if let Some(pid) = req.platform_id {
            let db = self.db.clone();
            let exists = spawn_db(move || {
                Ok::<bool, anyhow::Error>(kivotos_core::db::platforms::get(&db, pid)?.is_some())
            })
            .await?;
            if !exists {
                return Err(ErrorData::invalid_params(format!("platform {pid} not found"), None));
            }
        }

        let db = self.db.clone();
        spawn_db(move || {
            kivotos_core::db::games::set_platform_override(&db, req.game_id, req.platform_id)
        })
        .await?;
        ok_json(&serde_json::json!({
            "game_id": req.game_id,
            "platform_override": req.platform_id,
        }))
    }

    /// Library health summary: vault count, indexed games, platforms, and
    /// the most recent scan timestamp across all vaults.
    #[tool]
    async fn library_stats(&self) -> Result<String, ErrorData> {
        let db = self.db.clone();
        let stats = spawn_db(move || {
            let res: anyhow::Result<(i64, i64, i64, Option<String>)> = db.with_conn(|conn| {
                let sources: i64 = conn
                    .query_row("SELECT COUNT(*) FROM sources", [], |r| r.get(0))?;
                let games: i64 = conn
                    .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))?;
                let platforms: i64 = conn
                    .query_row("SELECT COUNT(*) FROM platforms", [], |r| r.get(0))?;
                let last_scan: Option<String> = conn
                    .query_row("SELECT MAX(last_scan_at) FROM sources", [], |r| r.get(0))?;
                Ok((sources, games, platforms, last_scan))
            });
            res
        })
        .await?;
        let (sources, games, platforms, last_scan) = stats;
        let last_scan_ts = last_scan.as_deref().and_then(kivotos_core::db::parse_ts);
        ok_json(&serde_json::json!({
            "sources": sources,
            "games": games,
            "platforms": platforms,
            "last_scan_at": last_scan_ts.map(|t| t.to_string()),
        }))
    }
}

// ---------------------------------------------------------------------------
// Request types (deserialized from tool arguments, JSON Schema generated)
// ---------------------------------------------------------------------------

/// A vault/source id.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct IdRequest {
    /// Numeric source (vault) or game id.
    pub id: i64,
}

/// Arguments for `create_vault`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CreateVaultRequest {
    /// Absolute path to the ROM folder (local or UNC/SMB path).
    pub path: String,
    /// Source kind: `local` or `smb`. Defaults to `local`.
    #[serde(default)]
    pub kind: Option<String>,
    /// Optional human-friendly label.
    #[serde(default)]
    pub label: Option<String>,
}

/// Arguments for `list_games`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct ListGamesRequest {
    /// Optional platform key to filter by (e.g. `nintendo-game-boy-advance`).
    #[serde(default)]
    pub platform_key: Option<String>,
    /// Optional case-insensitive title search.
    #[serde(default)]
    pub q: Option<String>,
    /// 1-indexed page number (default 1).
    #[serde(default)]
    pub page: Option<i64>,
    /// Page size (default 50, max 500).
    #[serde(default)]
    pub page_size: Option<i64>,
}

/// Arguments for `set_game_platform`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetPlatformRequest {
    /// Game id to reclassify.
    pub game_id: i64,
    /// Target platform id, or `null` to clear the override.
    pub platform_id: Option<i64>,
}

/// Build the `/mcp` router segment. Loopback-only, same policy as admin.
pub fn mcp_router(db: std::sync::Arc<Database>) -> Router<crate::AppState> {
    let service = StreamableHttpService::new(
        move || Ok(KivotosMcp { db: db.clone() }),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );

    Router::<crate::AppState>::new()
        .nest_service("/mcp", service)
        .layer(axum::middleware::from_fn(mcp_loopback_guard))
}

/// Reject MCP requests coming from anything but loopback.
async fn mcp_loopback_guard(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    if !is_loopback(&addr) {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body("mcp endpoint is loopback-only".into())
            .expect("static body");
    }
    next.run(request).await
}
