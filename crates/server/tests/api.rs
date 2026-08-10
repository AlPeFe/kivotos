//! Integration tests for the kivotos HTTP server.
//!
//! We spin up the axum router in-process against an in-memory SQLite DB,
//! seed a source + a fake ROM file, and exercise the API end-to-end.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::connect_info::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use tower::ServiceExt;

use kivotos_server::{AppState, build_router};

async fn write_file(path: &std::path::Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    let mut f = File::create(path).await.unwrap();
    f.write_all(contents).await.unwrap();
}

struct Harness {
    db: Arc<kivotos_core::db::Database>,
    state: AppState,
    _tmp: tempfile::TempDir,
}

async fn setup() -> Harness {
    let tmp = tempfile::tempdir().unwrap();
    let source_path = tmp.path().join("roms");
    tokio::fs::create_dir_all(&source_path).await.unwrap();
    let rom_path = source_path.join("Pokemon Emerald.gba");
    write_file(&rom_path, b"GBA_ROM_BYTES_PADDING").await;

    let db = Arc::new(kivotos_core::db::Database::open_in_memory().unwrap());

    let source_id = {
        let db = db.clone();
        let path = source_path.clone();
        tokio::task::spawn_blocking(move || {
            kivotos_core::db::sources::add(&db, kivotos_core::domain::SourceKind::Local, &path, &None)
        })
        .await
        .unwrap()
        .unwrap()
    };
    let source = {
        let db = db.clone();
        tokio::task::spawn_blocking(move || kivotos_core::db::sources::get(&db, source_id))
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    };
    {
        let db = db.clone();
        tokio::task::spawn_blocking(move || kivotos_core::scanner::run_scan(&db, &source))
            .await
            .unwrap()
            .unwrap();
    }

    let cfg = kivotos_core::Config::from_env().unwrap();
    let state = AppState::new(db.clone(), cfg);

    Harness { db, state, _tmp: tmp }
}

fn request(method: &str, uri: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap()
}

fn request_from(method: &str, uri: &str, addr: SocketAddr) -> Request<Body> {
    let mut req = request(method, uri);
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

#[tokio::test]
async fn health_ok() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app.oneshot(request("GET", "/api/health")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn list_platforms_includes_gba() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app.oneshot(request("GET", "/api/platforms")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let arr = v.as_array().unwrap();
    assert!(arr.iter().any(|p| {
        p["key"].as_str().unwrap_or("") == "nintendo-game-boy-advance"
            && p["game_count"].as_i64().unwrap_or(0) >= 1
    }));
}

#[tokio::test]
async fn list_platforms_includes_pokemon_collection() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app.oneshot(request("GET", "/api/platforms")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let arr = v.as_array().unwrap();
    let pokemon = arr
        .iter()
        .find(|p| p["key"].as_str().unwrap_or("") == "pokemon")
        .expect("pokemon shelf should be present");
    assert_eq!(pokemon["is_collection"].as_bool(), Some(true));
    assert_eq!(pokemon["display_name"].as_str(), Some("Pokémon"));
    assert!(
        pokemon["game_count"].as_i64().unwrap_or(0) >= 1,
        "Pokemon Emerald fixture should be counted in the pokemon shelf"
    );
}

#[tokio::test]
async fn list_games_platform_pokemon_returns_pokemon_emerald() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app
        .oneshot(request("GET", "/api/games?platform=pokemon"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let items = v["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(items
        .iter()
        .any(|g| g["display_title"].as_str().unwrap_or("") == "Pokemon Emerald"));
    // The shelf must aggregate across sources/platforms, so the game keeps its
    // real platform info (Game Boy Advance here).
    assert!(items
        .iter()
        .any(|g| g["platform"]["key"].as_str().unwrap_or("") == "nintendo-game-boy-advance"));
}

#[tokio::test]
async fn list_games_returns_pokemon_emerald() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app
        .oneshot(request("GET", "/api/games?platform=nintendo-game-boy-advance"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let items = v["items"].as_array().unwrap();
    assert!(items
        .iter()
        .any(|g| g["display_title"].as_str().unwrap_or("") == "Pokemon Emerald"));
}

#[tokio::test]
async fn get_game_by_id_404_when_missing() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app.oneshot(request("GET", "/api/games/999999")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rom_download_full_body_updates_timestamp() {
    let h = setup().await;
    let db = h.db.clone();
    let game_id = {
        let db = db.clone();
        tokio::task::spawn_blocking(move || {
            let (games, _total) =
                kivotos_core::db::games::list_all(&db, Some("Pokemon Emerald"), 1, 10).unwrap();
            games[0].id
        })
        .await
        .unwrap()
    };

    let before = {
        let db = db.clone();
        let id = game_id;
        tokio::task::spawn_blocking(move || kivotos_core::db::games::get(&db, id).unwrap())
            .await
            .unwrap()
            .unwrap()
    };
    assert!(before.last_downloaded_at.is_none());

    let app = build_router(h.state);
    let resp = app
        .oneshot(request("GET", &format!("/api/roms/{game_id}/download")))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers().get(header::ACCEPT_RANGES).unwrap(), "bytes");
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    assert!(!bytes.is_empty());

    // Give the spawned tracker a beat to run.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let after = {
        let db = db.clone();
        let id = game_id;
        tokio::task::spawn_blocking(move || kivotos_core::db::games::get(&db, id).unwrap())
            .await
            .unwrap()
            .unwrap()
    };
    assert!(
        after.last_downloaded_at.is_some(),
        "download completion should set last_downloaded_at"
    );
}

#[tokio::test]
async fn rom_download_partial_range_returns_206() {
    let h = setup().await;
    let db = h.db.clone();
    let game_id = {
        let db = db.clone();
        tokio::task::spawn_blocking(move || {
            let (games, _) =
                kivotos_core::db::games::list_all(&db, Some("Pokemon Emerald"), 1, 10).unwrap();
            games[0].id
        })
        .await
        .unwrap()
    };

    let app = build_router(h.state);
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/roms/{game_id}/download"))
        .header(header::RANGE, "bytes=0-3")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
    assert!(resp.headers().get(header::CONTENT_RANGE).is_some());
    let _ = resp.into_body().collect().await.unwrap();
}

#[tokio::test]
async fn admin_route_forbidden_from_non_loopback() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app
        .oneshot(request_from(
            "GET",
            "/api/sources",
            "192.168.1.34:1234".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admin_route_allowed_from_loopback() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app
        .oneshot(request_from(
            "GET",
            "/api/sources",
            "127.0.0.1:1234".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn admin_route_allowed_remotely_with_token() {
    let h = setup().await;
    // Store an admin token in the settings table.
    let db = h.db.clone();
    tokio::task::spawn_blocking(move || {
        kivotos_core::db::settings::set(
            &db,
            kivotos_server::routes::session::ADMIN_TOKEN_SETTING_KEY,
            "sekret-token",
        )
        .unwrap()
    })
    .await
    .unwrap();

    let app = build_router(h.state);

    // Remote + correct token -> OK
    let req = Request::builder()
        .method("GET")
        .uri("/api/sources")
        .header("X-Admin-Token", "sekret-token")
        .body(Body::empty())
        .unwrap();
    let mut req = req;
    req.extensions_mut()
        .insert(ConnectInfo("192.168.1.34:1234".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Remote + wrong token -> Forbidden
    let req = Request::builder()
        .method("GET")
        .uri("/api/sources")
        .header("X-Admin-Token", "nope")
        .body(Body::empty())
        .unwrap();
    let mut req = req;
    req.extensions_mut()
        .insert(ConnectInfo("192.168.1.34:1234".parse::<SocketAddr>().unwrap()));
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn settings_put_and_get_roundtrip() {
    let h = setup().await;
    let db = h.db.clone();
    let app = build_router(h.state);

    // Save a ScreenScraper devid via the API (loopback = admin).
    let req = Request::builder()
        .method("PUT")
        .uri("/api/settings")
        .header("Content-Type", "application/json")
        .body(Body::from(
            r#"{"screenscraper_devid":"alex-dev","screenscraper_region":"eu"}"#.to_string(),
        ))
        .unwrap();
    let mut req = req;
    req.extensions_mut()
        .insert(ConnectInfo("127.0.0.1:1".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["screenscraper_devid"].as_str(), Some("alex-dev"));

    // Confirm it landed in the DB.
    let got = tokio::task::spawn_blocking(move || {
        kivotos_core::db::settings::get(
            &db,
            kivotos_core::db::settings::keys::SS_DEVID,
        )
        .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(got.as_deref(), Some("alex-dev"));
}

#[tokio::test]
async fn spa_root_serves_html() {
    let h = setup().await;
    let app = build_router(h.state);
    let resp = app.oneshot(request("GET", "/")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(
        html.contains("kivotos") || html.contains("<!doctype html>"),
        "expected HTML body"
    );
}
