//! `GET /api/session` – returns whether the caller is an admin.
//!
//! A caller is admin when:
//!   1. it connects from loopback (host machine), or
//!   2. it presents a valid admin token (`X-Admin-Token` header) matching
//!      `KIVOTOS_ADMIN_TOKEN` (env) or the `admin_token` row in `settings`.

use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::HeaderMap,
};
use serde::Serialize;
use std::net::SocketAddr;

use crate::routes::is_loopback;
use crate::routes::AppError;
use crate::AppState;

/// Header that carries the admin token for remote (non-loopback) clients.
pub const ADMIN_TOKEN_HEADER: &str = "x-admin-token";

/// Setting key where the admin token is stored when configured from the UI.
pub const ADMIN_TOKEN_SETTING_KEY: &str = "admin_token";

#[derive(Serialize)]
pub struct SessionResponse {
    pub is_admin: bool,
}

pub async fn get_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Json<SessionResponse> {
    Json(SessionResponse {
        is_admin: is_admin_request(&state, &addr, &headers).await,
    })
}

/// Extract the admin token from request headers, if present.
fn header_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(ADMIN_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// True if the request arrived via a reverse proxy / tunnel (`X-Forwarded-For`,
/// `CF-Connecting-IP`, or `Forwarded`), meaning a `127.0.0.1` peer is forwarding
/// external traffic and must not automatically get loopback admin privileges.
pub(crate) fn is_proxied(headers: &HeaderMap) -> bool {
    headers.contains_key("x-forwarded-for")
        || headers.contains_key("cf-connecting-ip")
        || headers.contains_key("forwarded")
}

/// True when the request is allowed to perform admin actions.
///
/// Direct loopback is always allowed. Remote or reverse-proxied callers must
/// present the admin token (env `KIVOTOS_ADMIN_TOKEN` takes precedence;
/// otherwise the `admin_token` row from the `settings` table). If no token is
/// configured at all, remote admin access stays locked (direct loopback only).
pub async fn is_admin_request(
    state: &AppState,
    addr: &SocketAddr,
    headers: &HeaderMap,
) -> bool {
    if is_loopback(addr) && !is_proxied(headers) {
        return true;
    }
    let Some(presented) = header_token(headers) else {
        return false;
    };

    // Env override wins over the DB-stored token.
    if let Some(expected) = &state.cfg.admin_token {
        return constant_time_eq(expected.as_bytes(), presented.as_bytes());
    }

    let db = state.db.clone();
    let expected = tokio::task::spawn_blocking(move || {
        kivotos_core::db::settings::get(&db, ADMIN_TOKEN_SETTING_KEY)
    })
    .await
    .ok()
    .and_then(|r| r.ok())
    .flatten();

    match expected {
        Some(exp) => constant_time_eq(exp.as_bytes(), presented.as_bytes()),
        None => false,
    }
}

/// Compare two byte slices without short-circuiting on length mismatches.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Helper used by admin handlers to enforce the admin guard.
///
/// Returns `Ok(())` for loopback or valid-token callers, `Err(Forbidden)`
/// otherwise.
pub async fn require_admin(
    state: &AppState,
    addr: &SocketAddr,
    headers: &HeaderMap,
) -> Result<(), AppError> {
    if is_admin_request(state, addr, headers).await {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "admin actions require localhost or a valid X-Admin-Token",
        ))
    }
}
