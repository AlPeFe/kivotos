//! Admin routes: add/remove sources, trigger scans, and reclassify games.
//!
//! All admin routes require either a loopback connection (host machine) or a
//! valid admin token (`X-Admin-Token` header) — see `routes::session`.

use std::net::SocketAddr;
use std::path::{Path as StdPath, PathBuf};

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::HeaderMap,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::AppState;
use crate::routes::AppError;
use crate::routes::session::require_admin;

#[derive(Deserialize)]
pub struct AddSourceBody {
    pub path: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub label: Option<String>,
}

fn default_kind() -> String {
    "local".to_string()
}

pub(crate) fn normalized_for_compare(path: &StdPath) -> String {
    let mut s = path.to_string_lossy().trim().to_string();
    if cfg!(windows) {
        s = s.replace('/', "\\");
    }
    while s.len() > 1 && (s.ends_with('\\') || s.ends_with('/')) {
        s.pop();
    }
    if cfg!(windows) {
        return s.to_ascii_lowercase();
    }
    s
}

pub(crate) fn normalize_source_path(raw: &str) -> PathBuf {
    let mut p = PathBuf::from(raw.trim());
    if let Ok(canonical) = std::fs::canonicalize(&p) {
        p = canonical;
    }
    let mut as_str = p.to_string_lossy().trim().to_string();
    if cfg!(windows) {
        as_str = as_str.replace('/', "\\");
    }
    while as_str.len() > 1 && (as_str.ends_with('\\') || as_str.ends_with('/')) {
        as_str.pop();
    }
    PathBuf::from(as_str)
}

#[derive(Serialize)]
pub struct SourceDto {
    pub id: i64,
    pub kind: String,
    pub path: String,
    pub label: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub added_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_scan_at: Option<OffsetDateTime>,
}

fn to_dto(s: kivotos_core::domain::Source) -> SourceDto {
    SourceDto {
        id: s.id,
        kind: s.kind.as_str().to_string(),
        path: s.path.to_string_lossy().to_string(),
        label: s.label,
        added_at: s.added_at,
        last_scan_at: s.last_scan_at,
    }
}

pub async fn list_sources(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Vec<SourceDto>>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let sources = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::sources::list(&db)
    })
    .await??;
    Ok(Json(sources.into_iter().map(to_dto).collect()))
}

pub async fn add_source(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<AddSourceBody>,
) -> Result<Json<SourceDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;

    let kind = kivotos_core::domain::SourceKind::parse(&body.kind)
        .ok_or_else(|| AppError::bad_request(format!("unknown source kind: {}", body.kind)))?;

    let path = normalize_source_path(&body.path);
    if !path.is_absolute() {
        return Err(AppError::bad_request("path must be absolute"));
    }
    if !path.exists() || !path.is_dir() {
        return Err(AppError::bad_request(format!(
            "path does not exist or is not a directory: {}",
            body.path
        )));
    }

    let duplicate = tokio::task::spawn_blocking({
        let db = state.db.clone();
        let needle = normalized_for_compare(&path);
        move || {
            let list = kivotos_core::db::sources::list(&db)?;
            Ok::<bool, anyhow::Error>(list
                .iter()
                .any(|s| normalized_for_compare(&s.path) == needle))
        }
    })
    .await??;
    if duplicate {
        return Err(AppError::bad_request("source path already added"));
    }

    let id = tokio::task::spawn_blocking({
        let db = state.db.clone();
        let label = body.label.clone();
        move || kivotos_core::db::sources::add(&db, kind, &path, &label)
    })
    .await??;

    let created = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::sources::get(&db, id)
    })
    .await??
    .ok_or_else(|| AppError::internal("source vanished right after insert"))?;

    Ok(Json(to_dto(created)))
}

pub async fn delete_source(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::sources::remove(&db, id)
    })
    .await??;
    Ok(Json(serde_json::json!({ "deleted": id })))
}

pub async fn scan_source(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let source = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::sources::get(&db, id)
    })
    .await??
    .ok_or_else(|| AppError::not_found(format!("source {id} not found")))?;

    let report = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::scanner::run_scan(&db, &source)
    })
    .await??;

    crate::routes::metadata::spawn_auto_scrape_if_enabled(state.clone());

    Ok(Json(serde_json::json!({
        "source_id": id,
        "discovered": report.discovered,
        "upserted": report.upserted,
        "removed": report.removed,
    })))
}

pub async fn scan_all_sources(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let sources = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::sources::list(&db)
    })
    .await??;

    let mut reports = Vec::with_capacity(sources.len());
    for src in sources {
        let path_str = src.path.to_string_lossy().to_string();
        let source_id = src.id;
        let db = state.db.clone();
        let report = tokio::task::spawn_blocking(move || {
            kivotos_core::scanner::run_scan(&db, &src)
        })
        .await??;
        reports.push(serde_json::json!({
            "source_id": source_id,
            "path": path_str,
            "discovered": report.discovered,
            "upserted": report.upserted,
            "removed": report.removed,
        }));
    }

    crate::routes::metadata::spawn_auto_scrape_if_enabled(state.clone());

    Ok(Json(serde_json::json!({ "scans": reports })))
}

#[derive(Deserialize)]
pub struct SetPlatformBody {
    /// `None` clears the override.
    pub platform_id: Option<i64>,
}

pub async fn set_platform_override(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<SetPlatformBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::games::set_platform_override(&db, id, body.platform_id)
    })
    .await??;
    Ok(Json(serde_json::json!({
        "game_id": id,
        "platform_override": body.platform_id,
    })))
}

#[derive(Deserialize)]
pub struct SetClassificationBody {
    /// `"game"`, `"mod"`, or `""` to clear the kind override.
    #[serde(default)]
    pub item_kind: Option<String>,
    /// Link this mod to a base game id.
    #[serde(default)]
    pub parent_game_id: Option<i64>,
    /// Explicitly clear/unlink `parent_game_id` (and lock it against auto-linking).
    #[serde(default)]
    pub clear_parent: bool,
}

pub async fn set_classification(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<SetClassificationBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;

    let (update_kind, parsed_kind) = match body.item_kind.as_deref() {
        None => (false, None),
        Some("") => (true, None),
        Some(raw) => {
            let k = kivotos_core::domain::ItemKind::parse(raw)
                .ok_or_else(|| AppError::bad_request(format!("unknown item_kind: {raw}")))?;
            (true, Some(k))
        }
    };

    let (update_parent, parent_id) = if body.clear_parent {
        (true, None)
    } else if let Some(pid) = body.parent_game_id {
        if pid == id {
            return Err(AppError::bad_request("a game cannot be a mod of itself"));
        }
        (true, Some(pid))
    } else {
        (false, None)
    };

    if !update_kind && !update_parent {
        return Err(AppError::bad_request(
            "provide item_kind, parent_game_id, or clear_parent",
        ));
    }

    let updated = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || -> Result<kivotos_core::domain::Game, AppError> {
            if kivotos_core::db::games::get(&db, id)?.is_none() {
                return Err(AppError::not_found(format!("game {id} not found")));
            }
            if let Some(pid) = parent_id {
                if kivotos_core::db::games::get(&db, pid)?.is_none() {
                    return Err(AppError::not_found(format!("parent game {pid} not found")));
                }
            }
            kivotos_core::db::games::set_classification(
                &db,
                id,
                update_kind,
                parsed_kind,
                update_parent,
                parent_id,
            )?;
            let g = kivotos_core::db::games::get(&db, id)?
                .ok_or_else(|| AppError::not_found(format!("game {id} not found")))?;
            Ok(g)
        }
    })
    .await??;

    Ok(Json(serde_json::json!({
        "game_id": updated.id,
        "item_kind": updated.effective_kind(),
        "parent_game_id": updated.parent_game_id,
    })))
}

pub async fn relink_mods(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let linked = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || kivotos_core::db::games::auto_link_mods(&db)
    })
    .await??;
    Ok(Json(serde_json::json!({ "linked": linked })))
}
