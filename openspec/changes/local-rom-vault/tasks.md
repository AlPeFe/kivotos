## 1. Workspace & foundation

- [x] 1.1 Convert root `Cargo.toml` to a workspace with members `crates/core`, `crates/server`, `crates/app`; add shared profile settings
- [x] 1.2 Create `crates/core` (lib): `Cargo.toml`, empty `src/lib.rs` with module declarations
- [x] 1.3 Create `crates/server` (bin/lib): `Cargo.toml`, empty `src/lib.rs`
- [x] 1.4 Create `crates/app` (bin): `Cargo.toml`, empty `src/main.rs`
- [x] 1.5 Add `crates/core/src/config` module: `Config { port: u16, data_dir: PathBuf, log_level: String }` with defaults (port 7300, `~/.kivotos/`) and env overrides (`KIVOTOS_PORT`, `KIVOTOS_DATA_DIR`, `KIVOTOS_LOG`)
- [x] 1.6 Add `tracing` + `tracing-subscriber` initialization helper in `core` (or `server`)
- [x] 1.7 Verify workspace builds (`cargo check --workspace`) and add a `.gitignore` for `target/`

## 2. Domain & platform mapping

- [x] 2.1 Define domain types in `crates/core/src/domain`: `Source { id, kind, path, label, added_at, last_scan_at }`, `SourceKind { Local, Smb/Unc }`, `Platform { id, key, display_name, color }`, `Game { id, source_id, relative_path, file_name, display_title, extension, size_bytes, platform_id, platform_override, last_downloaded_at, discovered_at }`
- [x] 2.2 Implement `crates/core/src/platform` with the static extension→platform table (GB/GBC/GBA/NES/SNES/N64/DS/3DS/GC/Wii/PS1/PSP + generic `Console CD` for `.iso`/`.chd`); include `key`, `display_name`, accent `color` per platform
- [x] 2.3 Implement folder-name heuristic resolver: given a file path and an ambiguous extension, inspect parent folder segments against hint list (`PS2`, `Wii`, `GameCube`, `PSP`, `PSX`...) → returns platform key or `None`
- [x] 2.4 Implement `core::platform::resolve(path, extension) -> PlatformKey` tying together the direct map, the archive-name sniffing, and the folder heuristic, with `Console CD` as final fallback
- [x] 2.5 Add unit tests for platform resolution: direct extension, folder hint match, fallback, archive-by-name

## 3. Title cleaning

- [x] 3.1 Implement `core::title::clean(file_name: &str) -> String`: strip extension, strip parenthetical region/revision tags, strip bracket tags, strip leading `NNNN - ` numeric prefix, collapse whitespace, trim
- [x] 3.2 Add unit tests covering No-Intro names, numbered NDS dumps, names with multiple tags, names with no tags

## 4. Persistence layer

- [x] 4.1 Add `rusqlite` + `refinery` deps to `core`; create migrations dir `crates/core/migrations` with `V1__initial.sql` creating `sources`, `platforms`, `games` tables and a `platforms` seed from the static platform map
- [x] 4.2 Implement `core::db::Database` wrapping `Arc<Mutex<Connection>>` (or r2d2 pool) with `open(path)` that applies migrations and seeds platforms idempotently
- [x] 4.3 Implement repository methods: `sources::{add, list, remove, touch_scan}`, `games::{upsert_many, list_by_platform, search, get, set_platform_override, touch_downloaded, delete_missing}`, `platforms::list_with_counts`
- [x] 4.4 Add integration tests (temp file DB): fresh start creates schema; upsert preserves `last_downloaded_at` and `platform_override` on re-scan; effective platform = `COALESCE(override, auto)`

## 5. Scanner

- [x] 5.1 Implement `core::scanner::scan_source(source) -> Vec<DiscoveredGame>` using `jwalk` (or `ignore`) for parallel recursive walk
- [x] 5.2 For each file: resolve platform via `platform::resolve`; if `None` (unrecognized extension), skip; compute `display_title` via `title::clean`; capture `relative_path`, `size_bytes`, `extension`, `file_name`
- [x] 5.3 Implement scan orchestration: for a source, fetch existing entries, diff by `relative_path`, upsert new/changed, delete missing, preserve `last_downloaded_at` + `platform_override`; update `sources.last_scan_at`
- [x] 5.4 Handle read errors (permission denied, disappeared file) gracefully with a warning log, not a hard abort
- [x] 5.5 Add tests with a temp directory fixture (drop a `.gba`, a `.nds`, a `.zip`, an unrelated `.txt`, and an `.iso` under a `/PS2/` folder)

## 6. Server: browse API

- [x] 6.1 Set up `crates/server` with axum router skeleton: `build_router(state) -> Router`, `AppState { db, config }`, `serve(state, port) -> JoinHandle`
- [x] 6.2 Implement `GET /api/health` → `{ status: "ok" }`
- [x] 6.3 Implement `GET /api/session` → `{ is_admin: bool }` based on `ConnectInfo<SocketAddr>` loopback check
- [x] 6.4 Implement `GET /api/platforms` → list with `game_count`
- [x] 6.5 Implement `GET /api/games?platform=&q=&page=&pageSize=` → paginated search (case-insensitive `display_title` LIKE)
- [x] 6.6 Implement `GET /api/games/:id` → single game or 404
- [x] 6.7 Add serde DTOs and mapping from domain; ensure datetime serialization is ISO-8601

## 7. Server: ROM download + tracking

- [x] 7.1 Implement `GET /api/roms/:id/download` returning the file via `tower_http::services::ServeFile` (or manual `Body::from_stream` with `tokio::fs::File`); include `Content-Disposition: attachment; filename="<original>"`
- [x] 7.2 Ensure `Accept-Ranges: bytes` header is present and `200`/`206` responses work (verify with curl range request)
- [x] 7.3 Implement response-completion tracking: wrap the body so `last_downloaded_at` is updated only when the stream ends without error; verify aborted downloads do NOT update it
- [x] 7.4 Return `410 Gone` JSON error if the file is missing on disk
- [x] 7.5 Add integration tests: full download, partial range, aborted download leaves timestamp untouched

## 8. Server: admin (localhost-gated) mutations

- [x] 8.1 Implement `RequireLoopback` middleware/extractor that returns `403 Forbidden` for non-loopback origins
- [x] 8.2 Mount mutation routes behind `RequireLoopback`: `POST /api/sources` (add), `DELETE /api/sources/:id`, `POST /api/sources/:id/scan`, `POST /api/sources/scan-all`, `PATCH /api/games/:id/platform` (override)
- [x] 8.3 Validate `POST /api/sources` body (`{ path, kind, label? }`): reject non-absolute or unreachable paths with `400`
- [x] 8.4 Run scans on a Tokio blocking task so the request can either await completion (small libraries) or return `202` with the scan happening in the background (decide at impl time; prefer `202` + refresh-on-poll)
- [x] 8.5 Add tests: localhost can mutate, remote gets `403`, invalid path returns `400`

## 9. Embedded Web UI serving

- [x] 9.1 Add `include_dir` dep to `server`; embed `../ui/dist` at build time (gracefully handle missing dir in dev with a clear compile error / fallback placeholder)
- [x] 9.2 Implement static-asset fallback router: `/api/*` takes precedence; unknown paths return embedded `index.html` (SPA mode); known asset paths under `/assets/*` are served with correct `Content-Type`
- [x] 9.3 Add `GET /api/openapi.json` (optional) or at least document the routes in a README

## 10. Web UI (SPA)

- [x] 10.1 Scaffold `ui/` with Vite + Svelte (or React) + TypeScript + TailwindCSS; configure build output to `ui/dist`
- [x] 10.2 API client module (`ui/src/api.ts`) with typed fetch wrappers for all `/api/*` endpoints
- [x] 10.3 Home view: grid of platform tiles (name, color strip, count, placeholder glyph); hide empty platforms
- [x] 10.4 Platform view: responsive game grid (mobile 1–2 cols, desktop 5–8 cols) with `display_title`, size, placeholder thumbnail (color + first letter), "downloaded before" indicator
- [x] 10.5 Search box (client-side filter or `?q=` query)
- [x] 10.6 Game detail view: full title, original filename, size, platform, `last_downloaded_at` (relative time or "never"), Download button linking to `/api/roms/:id/download`
- [x] 10.7 Admin panel (conditional on `/api/session.is_admin`): Add source form, sources list with Re-scan per source and Scan-all, error display
- [x] 10.8 Reclassify dropdown on game detail (admin only): `PATCH /api/games/:id/platform`
- [x] 10.9 Mobile-first styling pass: 44px touch targets, full-width Download button on mobile, reflow breakpoints

## 11. Tauri desktop shell

- [x] 11.1 Add Tauri 2 to `crates/app`: `Cargo.toml`, `tauri.conf.json`, `build.rs`; configure webview to load `http://localhost:<port>`
- [x] 11.2 `main.rs`: init tracing, load config, spawn server on Tokio runtime, run Tauri event loop; ensure server shuts down on exit
- [x] 11.3 Startup banner: print port + resolved LAN URLs (`http://<ip>:<port>` for each non-loopback IPv4) and ASCII QR (or render QR in-webview on a first-run screen)
- [x] 11.4 System tray: icon with "Open" (focus webview) and "Quit" actions; default window-close = exit
- [x] 11.5 Verify the binary launches, the webview loads the SPA, and a remote browser on the same LAN can also load it

## 12. Documentation & packaging

- [x] 12.1 Root `README.md`: overview, how to run in dev, how to build the single binary, configuration reference, LAN URL usage, security note about trusted-LAN model and external tunneling
- [x] 12.2 `AGENTS.md` (or `.opencode/AGENTS.md`) with the canonical build/lint/test commands for this workspace (so future sessions know them)
- [x] 12.3 Build a release binary for the host platform (Windows first) and smoke-test: launch, add a folder, scan, download from a phone
