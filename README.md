<p align="center">
  <img src="docs/logo.svg" alt="kivotos" width="180" />
</p>

<h1 align="center">kivotos</h1>

<p align="center">
  Your personal ROM library, accessible from any device on your network.
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.96+-deA584?logo=rust&logoColor=white" />
  <img alt="Axum" src="https://img.shields.io/badge/Axum-0.8-000000?logo=axterm&logoColor=white" />
  <img alt="Svelte" src="https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte&logoColor=white" />
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-5-3178C6?logo=typescript&logoColor=white" />
  <img alt="SQLite" src="https://img.shields.io/badge/SQLite-3-003B57?logo=sqlite&logoColor=white" />
  <img alt="Platform" src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux%20%7C%20macOS-blue" />
</p>

---

## What is kivotos?

**kivotos** is a small desktop app that turns your scattered ROM folders into a tidy,
browseable library you can reach from your phone, laptop, Steam Deck, or any device
on the same Wi-Fi.

You point it at one or more folders (local drives or network shares), it indexes
every game it recognizes, groups them by console, and gives you a clean web UI to
browse and download files on demand. No more digging through folder trees or
copying files by hand.

## What it does

- **Indexes your ROMs** — scans folders recursively and detects games by file
  extension (`.gba`, `.nds`, `.iso`, `.wbfs`, `.pbp`, archives like `.zip`/`.7z`, and many more).
- **Groups by platform** — each file is mapped to its console (Game Boy Advance,
  Nintendo DS, PlayStation 2, etc.), with folder-name hints for ambiguous formats.
- **Cleans filenames** — turns `1234 - Pokémon Diamond (J) [!].nds` into
  `Pokémon Diamond` automatically.
- **Serves a web UI** — open `http://<your-pc>:7300` on any LAN device to browse
  and download.
- **Fast, resumable downloads** — full HTTP range support so large ISOs resume
  cleanly on flaky Wi-Fi.
- **Remembers what you pulled** — each game shows the last time it was downloaded.
- **One binary, zero setup** — no server config, no Docker, no external database.

## How to use it

1. **Launch the app** — a window opens showing your library (empty at first).
2. **Go to Sources → Add** — paste a folder path like `D:\ROMs` or `\\nas\roms`,
   then hit **Scan**.
3. **Browse** — platforms appear as cards on the home screen. Click one to see its games.
4. **Download from anywhere** — on your phone or other devices, open the LAN URL
   printed at startup (e.g. `http://192.168.1.50:7300`) and pull files directly.

The host machine (localhost) can add/remove sources and trigger rescans. Remote
devices on the LAN get read-only access to browse and download.

## Tech stack

| Layer        | Technology                                         |
| ------------ | -------------------------------------------------- |
| Core logic   | **Rust** — scanner, platform mapping, title cleaner |
| Storage      | **SQLite** via `rusqlite` + `refinery` migrations  |
| HTTP server  | **Axum** + `tower-http` (range-aware streaming)    |
| Desktop shell| `tao` + `wry` webview (single binary)              |
| Web UI       | **Svelte 5** + TypeScript + TailwindCSS + Vite     |
| Design       | Dark **Bento Grid** layout                         |

## Repository layout

```text
.
├── crates/
│   ├── core/      # domain, scanner, db, config (no framework deps)
│   ├── server/    # axum routes, downloads, embedded SPA
│   └── app/       # desktop shell (tao + wry webview)
├── ui/            # Svelte + Tailwind SPA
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

| Variable          | Default                  | Description                |
| ----------------- | ------------------------ | -------------------------- |
| `KIVOTOS_PORT`    | `7300`                   | HTTP server port           |
| `KIVOTOS_DATA_DIR`| OS data dir (`%APPDATA%\kivotos` on Windows) | Where the DB lives |
| `KIVOTOS_LOG`     | `info`                   | Log level                  |

The SQLite catalog lives at `<data_dir>/kivotos.db`.

## Security model

kivotos assumes a **trusted LAN**:

- Browse and download endpoints are open on `0.0.0.0:<port>`.
- Mutation endpoints (add/remove sources, rescan, reclassify) are restricted to
  `127.0.0.1` / `::1` — only the host machine can change the library.
- No built-in auth or TLS.

If you want to expose it externally, put it behind a tunnel with access controls
(e.g. Cloudflare Tunnel + Access). Direct public exposure without auth is not
recommended.

## API

A read-only JSON API is available for scripting/integration:

- `GET /api/health`
- `GET /api/openapi.json` — full schema
- `GET /api/platforms`
- `GET /api/games?platform=&q=&page=&pageSize=`
- `GET /api/games/{id}`
- `GET /api/roms/{id}/download` — streamed, range-aware

Admin-only (localhost): `/api/sources`, `/api/sources/{id}/scan`, `/api/games/{id}/platform`.

## MCP (AI agent integration)

kivotos exposes a **Model Context Protocol** server over Streamable HTTP at
`/mcp` (loopback-only, same policy as admin routes). AI agents with an MCP
client can drive the library directly: register vaults, scan, browse, and
reclassify games.

Tools: `list_vaults`, `create_vault`, `remove_vault`, `scan_vault`,
`scan_all_vaults`, `list_platforms`, `list_games`, `get_game`,
`set_game_platform`, `library_stats`.

Connect Hermes Agent (or any MCP client) with:

```yaml
mcp_servers:
  kivotos:
    url: "http://127.0.0.1:7300/mcp"
```

Tools appear as `mcp_kivotos_*`. Requires the kivotos app to be running.

## License

Personal project. See repository for details.
