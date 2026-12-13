<p align="center">
  <img src="docs/logo.svg" alt="kivotos" width="96" />
</p>

<h1 align="center">kivotos</h1>

<p align="center">
  Local ROM vault and LAN file server with metadata scraping and mod tracking.
</p>

<p align="center">
  <img alt="ARC" src="https://img.shields.io/badge/ARC-kivotos-f58a6c?labelColor=141513" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.96+-1d1f1c?labelColor=141513" />
  <img alt="Svelte" src="https://img.shields.io/badge/Svelte-5-1d1f1c?labelColor=141513" />
</p>

---

## Overview

**kivotos** is a single-binary desktop app that indexes local or network ROM folders into a SQLite catalog and serves them over your LAN. Open `http://<host>:7300` from a phone, handheld, or browser to browse by platform, inspect metadata, and download ROMs or patches with HTTP range resume.

Part of the `alpefe` / `polaper` **Systems & Archives (`ARC`)** line.

## Capabilities

- **Recursive ROM indexing** — detects console platforms by file extension (`.gba`, `.nds`, `.iso`, `.wbfs`, `.pbp`, `.zip`, `.7z`, etc.) and folder hints, cleaning noisy filenames automatically.
- **Metadata & cover art** — fetches covers, synopses, ratings, and release details from ScreenScraper and SteamGridDB, with per-title custom query overrides.
- **Mods & ROM hacks** — separates patches (`.ips`, `.bps`, `.xdelta`, `.ups`), translations, and ROM hacks into a dedicated catalog, linked to their base games for one-click downloads.
- **Resumable LAN downloads** — full HTTP range streaming and download history tracking.
- **Single binary, local state** — embedded Axum server, `tao` + `wry` webview shell, SQLite database, no external services required.

## Usage

1. Launch the app (`cargo run -p kivotos-app`).
2. Open **Sources**, register one or more folders (`D:\ROMs`, `/mnt/roms`, `\\nas\roms`), and run **Scan**.
3. Optionally configure ScreenScraper or SteamGridDB credentials in **Settings** and scrape metadata.
4. Open the LAN URL printed at startup (e.g. `http://192.168.1.50:7300`) from any device on the same network.

## Stack

| Layer         | Implementation                                    |
| ------------- | ------------------------------------------------- |
| Core          | Rust — scanner, platform detection, SQLite catalog |
| Metadata      | ScreenScraper + SteamGridDB client                |
| HTTP server   | Axum + `tower-http` (range-aware streaming)       |
| Desktop shell | `tao` + `wry` webview + tray icon                 |
| Web UI        | Svelte 5 + TypeScript + TailwindCSS + Vite        |

## Repository layout

```text
.
├── crates/
│   ├── core/      # domain, scanner, db, config
│   ├── metadata/  # ScreenScraper & SteamGridDB clients
│   ├── server/    # axum routes, downloads, embedded SPA, MCP
│   └── app/       # desktop shell (tao + wry webview)
├── ui/            # Svelte + Tailwind SPA
├── docs/          # brand assets
└── openspec/      # change/spec artifacts
```

## Build from source

Requirements: **Rust stable** (1.96+) and **Node.js** with npm.

```bash
# Build the web UI
npm --prefix ui install
npm --prefix ui run build

# Check, test, and run
cargo check --workspace --tests
cargo test --workspace
cargo run -p kivotos-app
```

Headless health check (no window, for CI):

```bash
cargo run -p kivotos-app -- --self-test
```

Release build:

```bash
cargo build --release --workspace
```

## Configuration

All optional, via environment variables:

| Variable           | Default                                      | Description         |
| ------------------ | -------------------------------------------- | ------------------- |
| `KIVOTOS_PORT`     | `7300`                                       | HTTP server port    |
| `KIVOTOS_DATA_DIR` | OS data dir (`%APPDATA%\kivotos` on Windows) | Database directory  |
| `KIVOTOS_LOG`      | `info`                                       | Log level           |

The SQLite catalog lives at `<data_dir>/kivotos.db`.

## Security model

kivotos assumes a **trusted LAN**:

- Browse and download endpoints listen on `0.0.0.0:<port>`.
- Admin routes (sources, scans, metadata scraping, classification) are restricted to `127.0.0.1` / `::1`, or authenticated via an optional `X-Admin-Token` configured in **Settings**.
- No built-in TLS. Place behind a tunnel with access control if exposing outside your LAN.

## API

Read endpoints:

- `GET /api/health`
- `GET /api/openapi.json`
- `GET /api/platforms`
- `GET /api/games?platform=&kind=&parent_game_id=&q=&page=&pageSize=`
- `GET /api/mods?platform=&q=&parent_game_id=&page=&pageSize=`
- `GET /api/games/{id}`
- `GET /api/games/{id}/mods`
- `GET /api/metadata/stats`
- `GET /api/roms/{id}/download`

Admin endpoints (localhost or `X-Admin-Token`): `/api/sources`, `/api/sources/{id}/scan`, `/api/games/{id}/platform`, `/api/games/{id}/classification`, `/api/games/{id}/scrape`, `/api/scrape-all`, `/api/settings`.

## MCP

kivotos exposes a **Model Context Protocol** server over Streamable HTTP at `/mcp` (loopback-only).

```yaml
mcp_servers:
  kivotos:
    url: "http://127.0.0.1:7300/mcp"
```

## License

Personal project. See repository for details.
