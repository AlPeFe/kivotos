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

#[tokio::test]
async fn mods_are_separated_and_visible_from_base_game() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("roms");
    write_file(&root.join("GBA/Pokemon Emerald.gba"), b"BASE_ROM").await;
    write_file(&root.join("GBA/Mods/Pokemon Emerald Kaizo.gba"), b"KAIZO_HACK").await;
    write_file(&root.join("GBA/Pokemon Emerald Hard.bps"), b"BPS_PATCH").await;
    write_file(&root.join("GBA/Standalone [Mod].gba"), b"UNLINKED_MOD").await;

    let db = Arc::new(kivotos_core::db::Database::open_in_memory().unwrap());
    let source_id = tokio::task::spawn_blocking({
        let db = db.clone();
        let path = root.clone();
        move || {
            kivotos_core::db::sources::add(&db, kivotos_core::domain::SourceKind::Local, &path, &None)
        }
    })
    .await
    .unwrap()
    .unwrap();
    let source = tokio::task::spawn_blocking({
        let db = db.clone();
        move || kivotos_core::db::sources::get(&db, source_id)
    })
    .await
    .unwrap()
    .unwrap()
    .unwrap();
    tokio::task::spawn_blocking({
        let db = db.clone();
        move || kivotos_core::scanner::run_scan(&db, &source)
    })
    .await
    .unwrap()
    .unwrap();

    let cfg = kivotos_core::Config::from_env().unwrap();
    let state = AppState::new(db.clone(), cfg);
    let app = build_router(state);

    // 1. GET /api/games returns ONLY video games (not mods), with mod_count = 2.
    let resp = app.clone().oneshot(request("GET", "/api/games")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "only base game should appear in /api/games: {v}");
    let emerald_id = items[0]["id"].as_i64().unwrap();
    assert_eq!(items[0]["display_title"], "Pokemon Emerald");
    assert_eq!(items[0]["item_kind"], "game");
    assert_eq!(items[0]["mod_count"], 2);

    // 2. GET /api/mods returns all 3 mods; 2 linked to Pokemon Emerald, 1 unlinked.
    let resp = app.clone().oneshot(request("GET", "/api/mods")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let mod_items = v["items"].as_array().unwrap();
    assert_eq!(mod_items.len(), 3, "all 3 mods should appear in /api/mods: {v}");
    let linked_count = mod_items
        .iter()
        .filter(|m| m["parent_game_id"].as_i64() == Some(emerald_id))
        .count();
    assert_eq!(linked_count, 2);

    // 3. GET /api/games/{id} exposes its available mods directly.
    let resp = app
        .clone()
        .oneshot(request("GET", &format!("/api/games/{emerald_id}")))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let detail: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let detail_mods = detail["mods"].as_array().expect("detail should include mods");
    assert_eq!(detail_mods.len(), 2);

    // 4. GET /api/games/{id}/mods returns the same 2 available mods.
    let resp = app
        .clone()
        .oneshot(request("GET", &format!("/api/games/{emerald_id}/mods")))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let game_mods: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(game_mods.as_array().unwrap().len(), 2);

    // 5. Manually link the standalone mod to Pokemon Emerald via PATCH /classification.
    let standalone_id = mod_items
        .iter()
        .find(|m| m["display_title"] == "Standalone")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    let mut patch_req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/games/{standalone_id}/classification"))
        .header("Content-Type", "application/json")
        .body(Body::from(format!(r#"{{"parent_game_id":{emerald_id}}}"#)))
        .unwrap();
    patch_req
        .extensions_mut()
        .insert(ConnectInfo("127.0.0.1:1".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(patch_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Now Pokemon Emerald has 3 available mods.
    let resp = app
        .clone()
        .oneshot(request("GET", &format!("/api/games/{emerald_id}/mods")))
        .await
        .unwrap();
    let game_mods: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(game_mods.as_array().unwrap().len(), 3);

    // 6. Metadata covers appear in /api/games list AND /api/metadata/stats reflects counts.
    tokio::task::spawn_blocking({
        let db = db.clone();
        move || {
            kivotos_core::db::metadata::upsert(
                &db,
                &kivotos_core::domain::GameMetadata {
                    game_id: emerald_id,
                    screenscraper_id: Some(25),
                    sgdb_id: Some(5066),
                    title: Some("Pokémon Emerald".into()),
                    synopsis: Some("Hoenn adventure".into()),
                    developer: Some("Game Freak".into()),
                    publisher: Some("Nintendo".into()),
                    genres: Some("RPG".into()),
                    release_date: Some("2005-10-21".into()),
                    rating: Some(18.0),
                    players: Some("1-4".into()),
                    cover_url: Some(format!("/media/{emerald_id}/cover.png")),
                    background_url: None,
                    logo_url: None,
                    scraped_at: time::OffsetDateTime::now_utc(),
                },
            )
            .unwrap();
        }
    })
    .await
    .unwrap();

    let resp = app.clone().oneshot(request("GET", "/api/games")).await.unwrap();
    let v: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        v["items"][0]["metadata"]["cover_url"].as_str(),
        Some(format!("/media/{emerald_id}/cover.png").as_str())
    );

    let resp = app
        .oneshot(request("GET", "/api/metadata/stats"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let stats: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(stats["total_games"], 1);
    assert_eq!(stats["total_mods"], 3);
    assert_eq!(stats["scraped"], 1);
    assert_eq!(stats["with_cover"], 1);
}

#[tokio::test]
async fn extended_settings_system_info_relink_and_cache_clear() {
    let h = setup().await;
    let app = build_router(h.state);

    // 1. Update extended settings (booleans, numbers, strings) via PUT /api/settings.
    let mut put_req = Request::builder()
        .method("PUT")
        .uri("/api/settings")
        .header("Content-Type", "application/json")
        .body(Body::from(
            r#"{
                "artwork_preference": "steamgriddb",
                "auto_scrape_on_scan": true,
                "md5_hash_limit_mb": 256,
                "mods_auto_detect": true,
                "mods_auto_link": false,
                "mods_folder_keywords": "fan-games, parches",
                "show_pokemon_collection": false,
                "default_view_mode": "list"
            }"#,
        ))
        .unwrap();
    put_req
        .extensions_mut()
        .insert(ConnectInfo("127.0.0.1:1".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(put_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(v["artwork_preference"], "steamgriddb");
    assert_eq!(v["auto_scrape_on_scan"], true);
    assert_eq!(v["md5_hash_limit_mb"], 256);
    assert_eq!(v["mods_auto_link"], false);
    assert_eq!(v["mods_folder_keywords"], "fan-games, parches");
    assert_eq!(v["show_pokemon_collection"], false);
    assert_eq!(v["default_view_mode"], "list");

    // 2. With show_pokemon_collection=false, /api/platforms omits the Pokémon shelf.
    let resp = app.clone().oneshot(request("GET", "/api/platforms")).await.unwrap();
    let plats: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(
        !plats.as_array().unwrap().iter().any(|p| p["key"] == "pokemon"),
        "pokemon shelf should be hidden when disabled in settings"
    );

    // 3. GET /api/system/info returns server diagnostics for admin.
    let resp = app
        .clone()
        .oneshot(request_from(
            "GET",
            "/api/system/info",
            "127.0.0.1:1".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let info: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(info["port"].as_u64().unwrap_or(0) > 0);
    assert_eq!(info["games_count"], 1);
    assert!(info["mcp_endpoint"].as_str().unwrap().ends_with("/mcp"));

    // 4. POST /api/mods/relink succeeds.
    let resp = app
        .clone()
        .oneshot(request_from(
            "POST",
            "/api/mods/relink",
            "127.0.0.1:1".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 5. DELETE /api/metadata/cache succeeds.
    let resp = app
        .oneshot(request_from(
            "DELETE",
            "/api/metadata/cache",
            "127.0.0.1:1".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn discovery_qr_and_password_bearer_auth_flow() {
    let h = setup().await;
    let app = build_router(h.state);

    // 1. Public discovery info works without auth.
    let resp = app
        .clone()
        .oneshot(request("GET", "/api/discovery/info"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let info: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(info["service"], "kivotos");
    assert_eq!(info["auth_required"], false);
    assert!(!info["vault_id"].as_str().unwrap_or("").is_empty());

    // 2. Enable vault password + Tailscale/Public URLs + require_auth_on_lan=true.
    let mut put_req = Request::builder()
        .method("PUT")
        .uri("/api/settings")
        .header("Content-Type", "application/json")
        .body(Body::from(
            r#"{
                "vault_name": "Kivotos Casa",
                "tailscale_url": "http://100.64.0.10:7300",
                "public_url": "https://roms.alpefe.me",
                "access_password": "mi-clave-super-secreta",
                "require_auth_on_lan": true
            }"#,
        ))
        .unwrap();
    put_req
        .extensions_mut()
        .insert(ConnectInfo("127.0.0.1:1".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(put_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let saved: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(saved["access_password_set"], true);
    assert_eq!(saved["require_auth_on_lan"], true);

    // 3. Remote client without token gets 401 Unauthorized on /api/games.
    let resp = app
        .clone()
        .oneshot(request_from(
            "GET",
            "/api/games",
            "192.168.1.50:9999".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 3b. Proxied request arriving via local reverse proxy (127.0.0.1 + X-Forwarded-For)
    //     must NOT bypass auth.
    let mut proxied = Request::builder()
        .method("GET")
        .uri("/api/games")
        .header("X-Forwarded-For", "203.0.113.42")
        .body(Body::empty())
        .unwrap();
    proxied
        .extensions_mut()
        .insert(ConnectInfo("127.0.0.1:9999".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(proxied).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 4. Login with wrong password fails with 403.
    let bad_login = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"password":"wrong","device_name":"Pixel"}"#))
        .unwrap();
    let resp = app.clone().oneshot(bad_login).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 5. Login with correct password issues a Bearer token.
    let ok_login = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("Content-Type", "application/json")
        .body(Body::from(
            r#"{"password":"mi-clave-super-secreta","device_name":"Pixel 9"}"#,
        ))
        .unwrap();
    let resp = app.clone().oneshot(ok_login).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let login_v: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let token = login_v["token"].as_str().expect("bearer token").to_string();
    assert_eq!(login_v["vault_name"], "Kivotos Casa");

    // 6. Remote client with Bearer token succeeds on /api/games.
    let mut authed = Request::builder()
        .method("GET")
        .uri("/api/games")
        .header("Authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    authed
        .extensions_mut()
        .insert(ConnectInfo("192.168.1.50:9999".parse::<SocketAddr>().unwrap()));
    let resp = app.clone().oneshot(authed).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 7. QR pairing endpoint returns kivotos://connect URI with Tailscale & Public URLs.
    let resp = app
        .oneshot(request_from(
            "GET",
            "/api/discovery/qr",
            "127.0.0.1:1".parse().unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let qr: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let uri = qr["connect_uri"].as_str().unwrap();
    assert!(uri.starts_with("kivotos://connect?"));
    assert!(uri.contains("ts=http%3A%2F%2F100.64.0.10%3A7300"));
    assert!(uri.contains("public=https%3A%2F%2Froms.alpefe.me"));
    assert!(qr["svg"].as_str().unwrap().contains("<svg"));
}

#[tokio::test]
async fn sync_folders_and_manifest_filtering() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("vault_roms");
    write_file(&root.join("GBA/Pokemon/Emerald.gba"), b"12345678").await;
    write_file(&root.join("GBA/Metroid Zero.gba"), b"123456").await;
    write_file(&root.join("NDS/Mario Kart DS.nds"), b"1234567890").await;
    write_file(&root.join("GBA/Pokemon/Emerald Kaizo.ips"), b"1234").await;

    let db = Arc::new(kivotos_core::db::Database::open_in_memory().unwrap());
    let source_id = {
        let db = db.clone();
        let path = root.clone();
        tokio::task::spawn_blocking(move || {
            kivotos_core::db::sources::add(
                &db,
                kivotos_core::domain::SourceKind::Local,
                &path,
                &Some("Mi Vault".to_string()),
            )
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
    let app = build_router(AppState::new(db.clone(), cfg));

    // 1. Folders listing includes root, GBA, GBA/Pokemon, and NDS with recursive counts.
    let resp = app
        .clone()
        .oneshot(request("GET", "/api/sync/folders"))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let folders: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let arr = folders.as_array().unwrap();
    assert!(arr.iter().any(|f| f["key"] == format!("{source_id}:") && f["game_count"] == 3 && f["mod_count"] == 1));
    assert!(arr.iter().any(|f| f["key"] == format!("{source_id}:GBA") && f["game_count"] == 2 && f["mod_count"] == 1));
    assert!(arr.iter().any(|f| f["key"] == format!("{source_id}:GBA/Pokemon") && f["game_count"] == 1 && f["mod_count"] == 1));
    assert!(arr.iter().any(|f| f["key"] == format!("{source_id}:NDS") && f["game_count"] == 1));

    // 2. POST manifest by specific folder (games only by default).
    let folder_req = Request::builder()
        .method("POST")
        .uri("/api/sync/manifest")
        .header("Content-Type", "application/json")
        .body(Body::from(
            serde_json::json!({
                "folders": [format!("{source_id}:GBA/Pokemon")],
                "kind": "game"
            })
            .to_string(),
        ))
        .unwrap();
    let resp = app.clone().oneshot(folder_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let m: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(m["total_items"], 1);
    assert_eq!(m["items"][0]["file_name"], "Emerald.gba");
    let emerald_id = m["items"][0]["id"].as_i64().unwrap();

    // 3. POST manifest by platform + explicit individual game_id (union, deduplicated).
    let combo_req = Request::builder()
        .method("POST")
        .uri("/api/sync/manifest")
        .header("Content-Type", "application/json")
        .body(Body::from(
            serde_json::json!({
                "platforms": ["nintendo-ds"],
                "game_ids": [emerald_id],
                "kind": "game"
            })
            .to_string(),
        ))
        .unwrap();
    let resp = app.clone().oneshot(combo_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let m2: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(m2["total_items"], 2);
    assert_eq!(m2["total_bytes"], 18); // 8 + 10

    // 4. POST manifest with all=true & kind=all includes games + mods.
    let all_req = Request::builder()
        .method("POST")
        .uri("/api/sync/manifest")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"all":true,"kind":"all"}"#))
        .unwrap();
    let resp = app.clone().oneshot(all_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let m3: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(m3["total_items"], 4);
    assert_eq!(m3["total_bytes"], 28); // 8 + 6 + 10 + 4

    // 5. GET manifest by platform works too.
    let resp = app
        .oneshot(request(
            "GET",
            "/api/sync/manifest?platform=nintendo-game-boy-advance&kind=game",
        ))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let m4: serde_json::Value =
        serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(m4["total_items"], 2);
}
