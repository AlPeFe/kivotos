//! Embedded Web UI serving.
//!
//! The compiled SPA from `ui/dist` is embedded at build time via `include_dir`.
//! When `ui/dist` does not exist (typical during early development), we fall
//! back to a tiny placeholder HTML so the server still boots and serves the API.

use axum::{
    Router,
    body::Body,
    extract::Path,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use include_dir::{Dir, include_dir};

static UI_DIR: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../ui/dist");

const PLACEHOLDER_INDEX: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>kivotos</title>
  <style>
    body{font-family:system-ui,sans-serif;background:#0f1115;color:#ddd;margin:0;padding:2rem;line-height:1.5}
    code{background:#222;padding:.1em .3em;border-radius:3px}
  </style>
</head>
<body>
  <h1>kivotos server is running</h1>
  <p>The Web UI has not been built yet. Build it with <code>npm --prefix ui run build</code>.</p>
  <p>In the meantime, the JSON API is available under <code>/api/*</code>.</p>
</body>
</html>"#;

/// Build the static-asset sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(index))
        .route("/assets/{*path}", get(asset))
        .fallback(spa_fallback)
}

use crate::AppState;

async fn index() -> Response {
    serve_index()
}

async fn asset(Path(path): Path<String>) -> Response {
    let key = format!("assets/{path}");
    match UI_DIR.get_file(&key) {
        Some(f) => serve_bytes(
            f.contents(),
            mime_guess::from_path(&key).first_or_octet_stream().as_ref(),
        ),
        None => (StatusCode::NOT_FOUND, "asset not found").into_response(),
    }
}

/// Catch-all fallback: serve embedded asset if it exists, otherwise return
/// `index.html` so the SPA can route client-side.
async fn spa_fallback(uri: axum::http::Uri) -> Response {
    // Try a direct file lookup first.
    let lookup = uri.path().trim_start_matches('/');
    if lookup.is_empty() {
        return serve_index();
    }
    if let Some(f) = UI_DIR.get_file(lookup) {
        let mime = mime_guess::from_path(lookup)
            .first_or_octet_stream()
            .as_ref()
            .to_string();
        return serve_bytes(f.contents(), &mime);
    }
    // SPA fallback for unknown paths.
    serve_index()
}

fn serve_index() -> Response {
    if let Some(f) = UI_DIR.get_file("index.html") {
        return serve_bytes(f.contents(), "text/html; charset=utf-8");
    }
    // Placeholder (no UI built yet).
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    (StatusCode::OK, headers, Body::from(PLACEHOLDER_INDEX)).into_response()
}

fn serve_bytes(bytes: &[u8], content_type: &str) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type).unwrap(),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    (StatusCode::OK, headers, Body::from(bytes.to_vec())).into_response()
}
