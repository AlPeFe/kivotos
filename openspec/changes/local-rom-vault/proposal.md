## Why

Managing a personal ROM collection spread across local drives and network shares is painful: there is no single catalog, no easy way to browse from another device (phone, Steam Deck, another PC), and copying files means digging through folder trees. Existing solutions are either social/online (Steam) or manual file browsers. We want a **local-first manager** that catalogues ROMs by platform and exposes them over HTTP so any LAN device can browse and pull files on demand.

## What Changes

This change introduces **kivotos**, a single-binary desktop application (Tauri 2 shell + Rust core) with four new capabilities:

1. **Library** — register local/network source folders, scan them for ROM files by extension, map extensions to platforms, clean filenames into readable titles, and persist everything in SQLite.
2. **Download server** — embedded HTTP server (axum) that exposes a JSON API for browsing, serves ROM files with HTTP range support (resumable/streamed, large files), and records `last_downloaded_at` per game.
3. **Web UI** — one SPA (Tailwind + Svelte/React) served by the app, used both by the Tauri webview (host) and by remote LAN devices (mobile-first). Admin actions (add folder, rescan) are only enabled when the request originates from `127.0.0.1`.
4. **Desktop shell** — Tauri binary that boots the embedded server on a thread and opens a webview pointed at `http://localhost:PORT`. Prints the LAN URL (and QR) at startup.

The result: launch the app on the host → it indexes your ROM folders → you (and anyone on your WiFi) open `http://HOST_IP:PORT` on any device and download what you need.

## Capabilities

### New Capabilities
- `library`: source folder management, ROM scanning, platform detection (extension mapping + folder heuristic), filename→title cleaning, SQLite persistence.
- `download-server`: HTTP API for browsing platforms/games, streamed file serving with range requests, download-timestamp tracking, static serving of the embedded Web UI.
- `web-ui`: single-page app (grid of platforms → grid of games → game detail with Download button), responsive/mobile-first, admin panel gated to localhost.
- `desktop-shell`: Tauri 2 binary that hosts the server, opens the local webview, prints LAN URL + QR code, and provides a system tray.

### Modified Capabilities
<!-- None — this is a greenfield project. -->

## Impact

- **Code**: new Cargo workspace with three crates (`core`, `server`, `app`) plus a `ui/` directory for the SPA. No existing code to migrate (greenfield).
- **Dependencies (Rust)**: `tokio`, `axum`, `tower-http`, `rusqlite` (or `sqlx`), `jwalk`/`ignore`, `serde`, `tracing`, `tauri`. Migrations via `refinery` or embedded SQL.
- **Dependencies (UI)**: Svelte (or React) + Vite + TailwindCSS + TypeScript.
- **Persistence**: single SQLite file under user data dir (`~/.kivotos/kivotos.db` or OS equivalent).
- **Network**: process binds `0.0.0.0:PORT` (default `:7300`); on trusted LAN no auth. Internet exposure (if desired) is handled by the operator via Cloudflare Tunnel + Access, out of scope.
- **Platforms**: Windows first (UNC paths), Linux/macOS follow the same code paths via standard filesystem APIs.
