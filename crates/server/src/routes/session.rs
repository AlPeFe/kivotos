//! `GET /api/session` – returns whether the caller is an admin (loopback).

use axum::{
    Json,
    extract::{ConnectInfo, State},
};
use serde::Serialize;
use std::net::SocketAddr;

use crate::routes::is_loopback;
use crate::routes::AppError;
use crate::AppState;

#[derive(Serialize)]
pub struct SessionResponse {
    pub is_admin: bool,
}

pub async fn get_session(
    State(_state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Json<SessionResponse> {
    Json(SessionResponse {
        is_admin: is_loopback(&addr),
    })
}

/// Helper used by admin handlers to enforce the loopback guard.
pub fn require_admin_or_forbidden(addr: &SocketAddr) -> Result<(), AppError> {
    if is_loopback(addr) {
        Ok(())
    } else {
        Err(AppError::forbidden("admin actions are only allowed from localhost"))
    }
}
