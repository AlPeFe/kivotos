//! Optional vault access authentication (password + SHA-256 hashed Bearer tokens)
//! and LAN/Tailscale/DNS discovery & QR pairing endpoints.

use std::net::{IpAddr, SocketAddr};

use axum::{
    Json,
    Router,
    extract::{ConnectInfo, Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use kivotos_core::db::{settings, tokens};

use crate::AppState;
use crate::discovery;
use crate::routes::AppError;
use crate::routes::session::{is_admin_request, require_admin};

/// Public discovery & auth routes (never blocked by `vault_auth_guard`).
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/api/discovery/info", get(discovery_info))
        .route("/api/discovery/qr", get(discovery_qr))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/login", post(auth_login))
        .route("/api/auth/tokens", get(list_tokens))
        .route("/api/auth/tokens/{id}", delete(revoke_token))
}

// ---------------------------------------------------------------------------
// Password & token hashing (salted SHA-256)
// ---------------------------------------------------------------------------

pub fn sha256_hex(input: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(input);
    let digest = h.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Hash a user password with a fresh 16-byte random salt (`sha256$<salt>$<hash>`).
pub fn hash_password(password: &str) -> String {
    let salt = discovery::random_hex(16);
    let hash = sha256_hex(format!("{salt}:{password}").as_bytes());
    format!("sha256${salt}${hash}")
}

/// Constant-time verification of `password` against a stored `sha256$<salt>$<hash>`.
pub fn verify_password(password: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 3 || parts[0] != "sha256" {
        return false;
    }
    let candidate = sha256_hex(format!("{}:{password}", parts[1]).as_bytes());
    constant_time_eq(candidate.as_bytes(), parts[2].as_bytes())
}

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

/// True if `ip` is loopback or RFC1918 private LAN (not Tailscale CGNAT `100.64.0.0/10`
/// and not public Internet).
pub fn is_private_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// True if the request carries reverse-proxy forwarding headers (`X-Forwarded-For`,
/// `CF-Connecting-IP`, `Forwarded`), meaning a loopback/LAN TCP peer is actually
/// proxying an external client.
fn has_proxy_forwarding_headers(headers: &HeaderMap) -> bool {
    headers.contains_key("x-forwarded-for")
        || headers.contains_key("cf-connecting-ip")
        || headers.contains_key("forwarded")
}

/// Axum middleware protecting read/download/media routes when an access password
/// is configured. When no password is set, requests pass through untouched.
pub async fn vault_auth_guard(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let peer_ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip());
    let peer_addr = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0);
    let proxied = has_proxy_forwarding_headers(req.headers());

    let (pw_hash, require_on_lan) = match tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let pw = settings::get(&db, settings::keys::AUTH_PASSWORD_HASH)?
                .filter(|s| !s.is_empty());
            let req_lan =
                settings::get_bool(&db, settings::keys::AUTH_REQUIRE_ON_LAN, false)?;
            Ok::<_, anyhow::Error>((pw, req_lan))
        }
    })
    .await
    {
        Ok(Ok(pair)) => pair,
        _ => (None, false),
    };

    // No access password configured -> public vault (backwards compatible).
    if pw_hash.is_none() {
        return next.run(req).await;
    }

    // Direct loopback / private LAN bypass only when NOT proxied from outside.
    if !proxied {
        if let Some(ip) = peer_ip {
            if ip.is_loopback() {
                return next.run(req).await;
            }
            if !require_on_lan && is_private_lan_ip(ip) {
                return next.run(req).await;
            }
        }
    }

    // Admin token also grants access.
    if let Some(addr) = peer_addr {
        if is_admin_request(&state, &addr, req.headers()).await {
            return next.run(req).await;
        }
    }

    // Bearer token verification against SHA-256 hashes in `access_tokens`.
    if let Some(raw) = bearer_token(req.headers()) {
        let hash = sha256_hex(raw.as_bytes());
        let ok = tokio::task::spawn_blocking({
            let db = state.db.clone();
            move || tokens::verify_and_touch(&db, &hash)
        })
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or(false);
        if ok {
            return next.run(req).await;
        }
    }

    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({
            "error": "authentication required",
            "auth_required": true
        })),
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// Discovery & QR pairing routes
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct DiscoveryInfoDto {
    pub service: &'static str,
    pub vault_id: String,
    pub name: String,
    pub version: &'static str,
    pub port: u16,
    pub udp_port: u16,
    pub mdns_service: &'static str,
    pub auth_required: bool,
    pub require_auth_on_lan: bool,
    pub lan_urls: Vec<String>,
    pub tailscale_url: Option<String>,
    pub public_url: Option<String>,
}

async fn discovery_info(
    State(state): State<AppState>,
) -> Result<Json<DiscoveryInfoDto>, AppError> {
    let port = state.cfg.port;
    let info = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let vault_id = discovery::ensure_vault_id(&db);
            let name = settings::get_or(&db, settings::keys::VAULT_NAME, "kivotos")?;
            let auth_required = settings::get(&db, settings::keys::AUTH_PASSWORD_HASH)?
                .is_some_and(|s| !s.is_empty());
            let require_auth_on_lan =
                settings::get_bool(&db, settings::keys::AUTH_REQUIRE_ON_LAN, false)?;
            let tailscale_url = settings::get(&db, settings::keys::VAULT_TAILSCALE_URL)?
                .filter(|s| !s.trim().is_empty());
            let public_url = settings::get(&db, settings::keys::VAULT_PUBLIC_URL)?
                .filter(|s| !s.trim().is_empty());
            let lan_urls = discovery::detect_lan_urls(port);
            Ok::<_, anyhow::Error>(DiscoveryInfoDto {
                service: "kivotos",
                vault_id,
                name,
                version: env!("CARGO_PKG_VERSION"),
                port,
                udp_port: discovery::DISCOVERY_UDP_PORT,
                mdns_service: discovery::MDNS_SERVICE_TYPE,
                auth_required,
                require_auth_on_lan,
                lan_urls,
                tailscale_url,
                public_url,
            })
        }
    })
    .await??;

    Ok(Json(info))
}

#[derive(Serialize)]
pub struct DiscoveryQrDto {
    pub connect_uri: String,
    pub svg: String,
}

async fn discovery_qr(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<DiscoveryQrDto>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let port = state.cfg.port;
    let dto = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let vault_id = discovery::ensure_vault_id(&db);
            let name = settings::get_or(&db, settings::keys::VAULT_NAME, "kivotos")?;
            let auth_required = settings::get(&db, settings::keys::AUTH_PASSWORD_HASH)?
                .is_some_and(|s| !s.is_empty());
            let tailscale_url = settings::get(&db, settings::keys::VAULT_TAILSCALE_URL)?
                .filter(|s| !s.trim().is_empty());
            let public_url = settings::get(&db, settings::keys::VAULT_PUBLIC_URL)?
                .filter(|s| !s.trim().is_empty());
            let lan_urls = discovery::detect_lan_urls(port);
            let uri = discovery::build_connect_uri(
                &vault_id,
                &name,
                lan_urls.first().map(|s| s.as_str()),
                tailscale_url.as_deref(),
                public_url.as_deref(),
                auth_required,
            );
            let code = qrcode::QrCode::new(uri.as_bytes())?;
            let svg = code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(200, 200)
                .dark_color(qrcode::render::svg::Color("#1e1f1c"))
                .light_color(qrcode::render::svg::Color("#f6f6f2"))
                .build();
            Ok::<_, anyhow::Error>(DiscoveryQrDto {
                connect_uri: uri,
                svg,
            })
        }
    })
    .await??;

    Ok(Json(dto))
}

// ---------------------------------------------------------------------------
// Auth login & device token management
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct AuthStatusDto {
    pub auth_required: bool,
    pub authenticated: bool,
    pub is_lan: bool,
}

async fn auth_status(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<AuthStatusDto>, AppError> {
    let (pw_set, require_on_lan) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let pw = settings::get(&db, settings::keys::AUTH_PASSWORD_HASH)?
                .is_some_and(|s| !s.is_empty());
            let req_lan =
                settings::get_bool(&db, settings::keys::AUTH_REQUIRE_ON_LAN, false)?;
            Ok::<_, anyhow::Error>((pw, req_lan))
        }
    })
    .await??;

    let is_lan = is_private_lan_ip(addr.ip());
    let authenticated = if !pw_set || addr.ip().is_loopback() || (is_lan && !require_on_lan) {
        true
    } else if is_admin_request(&state, &addr, &headers).await {
        true
    } else if let Some(raw) = bearer_token(&headers) {
        let hash = sha256_hex(raw.as_bytes());
        tokio::task::spawn_blocking({
            let db = state.db.clone();
            move || tokens::verify_and_touch(&db, &hash)
        })
        .await??
    } else {
        false
    };

    Ok(Json(AuthStatusDto {
        auth_required: pw_set,
        authenticated,
        is_lan,
    }))
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub password: String,
    #[serde(default)]
    pub device_name: Option<String>,
}

#[derive(Serialize)]
pub struct LoginResponseDto {
    pub token: String,
    pub vault_id: String,
    pub vault_name: String,
}

async fn auth_login(
    State(state): State<AppState>,
    Json(body): Json<LoginBody>,
) -> Result<Json<LoginResponseDto>, AppError> {
    let device_name = body
        .device_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Android device")
        .to_string();

    let (vault_id, vault_name, stored_hash) = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || {
            let id = discovery::ensure_vault_id(&db);
            let name = settings::get_or(&db, settings::keys::VAULT_NAME, "kivotos")?;
            let pw = settings::get(&db, settings::keys::AUTH_PASSWORD_HASH)?
                .filter(|s| !s.is_empty());
            Ok::<_, anyhow::Error>((id, name, pw))
        }
    })
    .await??;

    if let Some(hash) = stored_hash {
        if !verify_password(&body.password, &hash) {
            return Err(AppError::forbidden("invalid access password"));
        }
    }

    let raw_token = discovery::random_hex(32);
    let token_hash = sha256_hex(raw_token.as_bytes());
    tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || tokens::insert(&db, &device_name, &token_hash)
    })
    .await??;

    Ok(Json(LoginResponseDto {
        token: raw_token,
        vault_id,
        vault_name,
    }))
}

async fn list_tokens(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Vec<tokens::AccessToken>>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let list = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || tokens::list(&db)
    })
    .await??;
    Ok(Json(list))
}

async fn revoke_token(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    require_admin(&state, &addr, &headers).await?;
    let removed = tokio::task::spawn_blocking({
        let db = state.db.clone();
        move || tokens::revoke(&db, id)
    })
    .await??;
    Ok(Json(serde_json::json!({ "revoked": removed, "id": id })))
}
