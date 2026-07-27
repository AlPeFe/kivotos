## ADDED Requirements

### Requirement: HTTP server bound to LAN

The application SHALL run an HTTP server (axum) bound to `0.0.0.0:<port>` (default `7300`) so that the host's webview can reach it via `http://localhost:<port>` and any other device on the LAN can reach it via `http://<host-ip>:<port>`. There MUST be no authentication in this version; trusted-LAN model.

#### Scenario: Host webview connects locally
- **WHEN** the Tauri shell opens its webview at `http://localhost:7300`
- **THEN** the server responds with the embedded Web UI HTML

#### Scenario: Remote device connects over LAN
- **WHEN** a phone on the same WiFi opens `http://192.168.1.50:7300`
- **THEN** the server responds with the same embedded Web UI HTML

---

### Requirement: Browse API

The server SHALL expose a read-only JSON API for browsing the catalog: list platforms (with game counts), list games (optionally filtered by platform, searchable by title), and get a single game's metadata.

#### Scenario: List platforms
- **WHEN** `GET /api/platforms` is called
- **THEN** the server returns a JSON array of `{ key, display_name, color, game_count }` sorted by display name

#### Scenario: List games by platform
- **WHEN** `GET /api/games?platform=nintendo-ds&q=mario&page=1&pageSize=50` is called
- **THEN** the server returns a paginated JSON array of games matching platform `nintendo-ds` whose `display_title` contains `mario` (case-insensitive), each with `{ id, display_title, file_name, size_bytes, platform_key, last_downloaded_at }`

#### Scenario: Get a single game
- **WHEN** `GET /api/games/:id` is called
- **THEN** the server returns full metadata for that game, or `404` if the id does not exist

---

### Requirement: Streamed ROM download with HTTP range support

The server SHALL serve ROM files via `GET /api/roms/:id/download`. Responses MUST include `Accept-Ranges: bytes`, correct `Content-Length`, and `Content-Type: application/octet-stream`. Both full-content (`200`) and partial-content (`206`) responses MUST be supported so downloads are resumable and parallelizable. File content MUST be streamed (never fully loaded into RAM), and compression MUST be disabled for this route.

#### Scenario: Full download
- **WHEN** a client requests `GET /api/roms/:id/download` with no `Range` header
- **THEN** the server responds `200 OK` with `Content-Length` equal to the file size and streams the entire file

#### Scenario: Resumable partial download
- **WHEN** a client requests `GET /api/roms/:id/download` with `Range: bytes=104857600-`
- **THEN** the server responds `206 Partial Content` with `Content-Range: bytes 104857600-<size-1>/<size>` and streams from byte 100 MiB onward

#### Scenario: Missing file on disk
- **WHEN** the requested game's file no longer exists on disk (e.g. deleted out-of-band)
- **THEN** the server responds `410 Gone` with a JSON error body and does not update `last_downloaded_at`

---

### Requirement: Download timestamp tracking

When a ROM download **completes successfully** (the response stream finishes without error), the server SHALL update `games.last_downloaded_at = now` for that game. A download that is aborted, ranges out multiple times, or fails MUST NOT update the timestamp. Partial range requests that complete SHALL also count.

#### Scenario: Successful download records timestamp
- **WHEN** a client downloads a ROM to completion
- **THEN** `games.last_downloaded_at` for that game is set to the current timestamp

#### Scenario: Aborted download does not record timestamp
- **WHEN** a client starts a download but disconnects mid-stream
- **THEN** `games.last_downloaded_at` is not modified

---

### Requirement: Admin actions restricted to localhost

Mutation endpoints (add/remove source, trigger rescan, update platform override, change settings) SHALL only be accepted when the request originates from `127.0.0.1` / `::1`. Requests from any other origin MUST receive `403 Forbidden`.

#### Scenario: Localhost can add a source
- **WHEN** `POST /api/sources` arrives from `127.0.0.1`
- **THEN** the source is added normally

#### Scenario: Remote cannot mutate
- **WHEN** `POST /api/sources` arrives from `192.168.1.34`
- **THEN** the server responds `403` and does not persist anything

---

### Requirement: Embedded Web UI static serving

The compiled Web UI assets SHALL be embedded into the server binary at build time (e.g. via `include_dir` or Rust's `include_str!`/`include_bytes!`) and served at `/` (with `/index.html` as the SPA fallback). API routes under `/api/*` MUST take precedence over static asset routes.

#### Scenario: Serve the SPA root
- **WHEN** `GET /` is requested
- **THEN** the server returns the embedded `index.html`

#### Scenario: SPA fallback for client-side routes
- **WHEN** `GET /platforms/nintendo-ds` is requested (a client-side route)
- **THEN** the server returns `index.html` (so the SPA can route client-side), not a 404

#### Scenario: Static asset
- **WHEN** `GET /assets/app.hash.js` is requested
- **THEN** the server returns the embedded asset with the correct `Content-Type`
