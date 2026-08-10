# MCP server integration

## Why

Kivotos has a clean HTTP API, but it is designed for the Svelte UI. AI agents
(Hermes, Claude Desktop, Cursor, ...) need a first-class, discoverable way to
drive the library: register new vaults, trigger rescans, query games, and
reclassify platforms. The Model Context Protocol (MCP) is the standard bridge
for this, and Hermes has a native MCP client.

## What Changes

This change adds a **Streamable HTTP MCP server** mounted inside the existing
axum router at `/mcp`, exposing the kivotos catalog as MCP tools.

- New module `crates/server/src/routes/mcp.rs`.
- Dependency: `rmcp` (official Rust MCP SDK) with `server`,
  `transport-streamable-http-server`, `schemars`, and `macros` features.
- Ten tools: `list_vaults`, `create_vault`, `remove_vault`, `scan_vault`,
  `scan_all_vaults`, `list_platforms`, `list_games`, `get_game`,
  `set_game_platform`, `library_stats`.
- All tools delegate to `kivotos-core` — no logic duplication.
- Endpoint is **loopback-only** (same policy as admin HTTP routes): local AI
  agents can mutate the library, LAN clients stay read-only.

## Capabilities

### New Capabilities

- `mcp-server`: Streamable HTTP MCP endpoint at `/mcp` (GET for SSE, POST for
  JSON-RPC), with per-session state via `LocalSessionManager`. Tool schemas are
  generated from Rust types via `schemars`.

### Modified Capabilities

- `download-server`: the axum router now also mounts the MCP router segment.

## Impact

- **Code**: one new module in `kivotos-server` (~350 lines), two lines added to
  the router. `kivotos-core` is untouched.
- **Dependencies (Rust)**: `rmcp 2.x` + `schemars` added to `kivotos-server`.
- **Network**: `/mcp` is served on the existing port (`7300`) but only accepts
  loopback peers. No new port, no new process.
- **Config**: none — the MCP server shares `AppState` (same DB, same config).
- **Security**: loopback guard middleware rejects non-loopback peers with
  `403`. The SDK's default `allowed_hosts` already restricts `Host` headers to
  loopback.

## Non-goals

- No stdio transport (out of scope; HTTP was chosen so the MCP server shares
  the app's DB connection and lifecycle).
- No auth/TLS (kivotos trusts the LAN; loopback-only policy applies).
