//! Integration tests for the MCP endpoint (`/mcp`).
//!
//! We drive the real MCP Streamable HTTP handshake over the axum router
//! (in-process, in-memory SQLite) and exercise the kivotos tools end-to-end:
//! initialize → tools/list → create_vault → scan_vault → list_games.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::connect_info::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use kivotos_server::{AppState, build_router};

const LOOPBACK: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 43210);
const REMOTE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)), 43210);

/// MCP client state captured from the initialize handshake.
struct McpClient {
    session_id: String,
    next_id: u64,
}

async fn setup() -> (Harness, McpClient, axum::Router) {
    let h = harness().await;
    let app = build_router(h.state.clone());
    let client = handshake(&app).await;
    (h, client, app)
}

struct Harness {
    state: AppState,
    _tmp: tempfile::TempDir,
}

async fn harness() -> Harness {
    let tmp = tempfile::tempdir().unwrap();
    let db = Arc::new(kivotos_core::db::Database::open_in_memory().unwrap());
    let cfg = kivotos_core::Config::from_env().unwrap();
    Harness {
        state: AppState::new(db, cfg),
        _tmp: tmp,
    }
}

fn json_request(method: &str, uri: &str, body: Value, session: Option<&str>, addr: SocketAddr) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::HOST, "127.0.0.1:7300");
    if let Some(sid) = session {
        builder = builder.header("mcp-session-id", sid);
    }
    let mut req = builder.body(Body::from(body.to_string())).unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

async fn post_json(app: &axum::Router, body: Value, session: Option<&str>, addr: SocketAddr) -> (StatusCode, Value) {
    let resp = app
        .clone()
        .oneshot(json_request("POST", "/mcp", body, session, addr))
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: Value = parse_mcp_body(&bytes);
    (status, v)
}

/// Parse an MCP response body: either plain JSON or a Streamable HTTP SSE
/// frame (`data: <json>` lines, as produced in stateful mode).
fn parse_mcp_body(bytes: &[u8]) -> Value {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    if text.is_empty() {
        return Value::Null;
    }
    // Try plain JSON first.
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return v;
    }
    // Otherwise, collect all `data:` lines from SSE frames.
    let mut last: Option<Value> = None;
    for line in text.lines() {
        if let Some(data) = line.strip_prefix("data:") {
            if let Ok(v) = serde_json::from_str::<Value>(data.trim()) {
                last = Some(v);
            }
        }
    }
    last.unwrap_or(Value::Null)
}

/// Run the MCP initialize handshake and return a client handle with the
/// session id.
async fn handshake(app: &axum::Router) -> McpClient {
    let init = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "kivotos-mcp-test", "version": "0.1.0" }
        }
    });
    let resp = app
        .clone()
        .oneshot(json_request("POST", "/mcp", init, None, LOOPBACK))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let session_id = resp
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .expect("server must return mcp-session-id")
        .to_string();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let v: Value = parse_mcp_body(&bytes);
    assert_eq!(v["jsonrpc"], "2.0");
    assert_eq!(v["id"], 1);
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");
    assert!(
        v["result"]["serverInfo"]["name"].as_str().is_some(),
        "handshake must return serverInfo.name: {v}"
    );

    // Send the initialized notification.
    let notif = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let (status, _) = post_json(app, notif, Some(&session_id), LOOPBACK).await;
    assert!(
        status == StatusCode::OK || status == StatusCode::ACCEPTED,
        "initialized notification should be accepted, got {status}"
    );

    McpClient { session_id, next_id: 2 }
}

impl McpClient {
    async fn call(
        &mut self,
        app: &axum::Router,
        tool: &str,
        args: Value,
    ) -> String {
        let id = self.next_id;
        self.next_id += 1;
        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        });
        let (status, v) = post_json(app, body, Some(&self.session_id), LOOPBACK).await;
        assert_eq!(status, StatusCode::OK, "tool {tool} failed: {v}");
        v["result"]["content"][0]["text"]
            .as_str()
            .map(String::from)
            .unwrap_or_default()
    }

    async fn list_tools(&mut self, app: &axum::Router) -> Vec<String> {
        let id = self.next_id;
        self.next_id += 1;
        let body = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/list" });
        let (status, v) = post_json(app, body, Some(&self.session_id), LOOPBACK).await;
        assert_eq!(status, StatusCode::OK);
        v["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    }
}

#[tokio::test]
async fn mcp_exposes_kivotos_tools() {
    let (_, mut client, app) = setup().await;
    let tools = client.list_tools(&app).await;
    for expected in [
        "list_vaults",
        "create_vault",
        "remove_vault",
        "scan_vault",
        "scan_all_vaults",
        "list_platforms",
        "list_games",
        "list_mods",
        "get_game",
        "get_game_mods",
        "set_game_platform",
        "set_game_classification",
        "library_stats",
    ] {
        assert!(tools.iter().any(|t| t == expected), "missing tool {expected}: {tools:?}");
    }
}

#[tokio::test]
async fn mcp_create_scan_list_roundtrip() {
    let (h, mut client, app) = setup().await;

    // Create a temp ROM folder to act as a new vault.
    let vault_dir = h._tmp.path().join("vault_gba");
    std::fs::create_dir_all(&vault_dir).unwrap();
    std::fs::write(vault_dir.join("Pokemon Emerald.gba"), b"GBA").unwrap();
    std::fs::write(vault_dir.join("readme.txt"), b"ignore").unwrap();

    // create_vault
    let created = client
        .call(&app, "create_vault", json!({
            "path": vault_dir.to_string_lossy(),
            "label": "GBA test vault"
        }))
        .await;
    let created: Value = serde_json::from_str(&created).unwrap();
    assert_eq!(created["label"], "GBA test vault");
    let source_id = created["id"].as_i64().unwrap();
    assert!(source_id > 0);

    // list_vaults → contains the new vault
    let listed = client.call(&app, "list_vaults", json!({})).await;
    let listed: Value = serde_json::from_str(&listed).unwrap();
    assert!(listed.as_array().unwrap().iter().any(|s| s["id"] == source_id));

    // scan_vault → 1 ROM discovered, .txt skipped
    let scanned = client.call(&app, "scan_vault", json!({ "id": source_id })).await;
    let scanned: Value = serde_json::from_str(&scanned).unwrap();
    assert_eq!(scanned["discovered"], 1, "only the .gba should be indexed: {scanned}");
    assert_eq!(scanned["upserted"], 1);

    // list_games with a title search → Pokemon Emerald, on GBA platform
    let games = client
        .call(&app, "list_games", json!({ "q": "pokemon" }))
        .await;
    let games: Value = serde_json::from_str(&games).unwrap();
    assert_eq!(games["total"], 1);
    let item = &games["items"][0];
    assert_eq!(item["display_title"], "Pokemon Emerald");

    // library_stats reflects the new state
    let stats = client.call(&app, "library_stats", json!({})).await;
    let stats: Value = serde_json::from_str(&stats).unwrap();
    assert_eq!(stats["sources"], 1);
    assert_eq!(stats["games"], 1);
    assert!(stats["last_scan_at"].is_string());

    // remove_vault → clean
    let removed = client.call(&app, "remove_vault", json!({ "id": source_id })).await;
    let removed: Value = serde_json::from_str(&removed).unwrap();
    assert_eq!(removed["deleted"], source_id);
    let stats = client.call(&app, "library_stats", json!({})).await;
    let stats: Value = serde_json::from_str(&stats).unwrap();
    assert_eq!(stats["sources"], 0);
    assert_eq!(stats["games"], 0);
}

#[tokio::test]
async fn mcp_rejects_remote_clients() {
    let (_, _, app) = setup().await;
    let init = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "remote", "version": "0.1.0" }
        }
    });
    let (status, _) = post_json(&app, init, None, REMOTE).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "non-loopback MCP must be rejected");
}

#[tokio::test]
async fn mcp_invalid_tool_returns_error() {
    let (_, client, app) = setup().await;
    let body = json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/call",
        "params": { "name": "does_not_exist", "arguments": {} }
    });
    let (status, v) = post_json(&app, body, Some(&client.session_id), LOOPBACK).await;
    assert_eq!(status, StatusCode::OK);
    assert!(v["error"].is_object(), "expected JSON-RPC error for unknown tool: {v}");
}
