## Context

This is a greenfield project (empty Cargo workspace named `kivotos`). The exploration phase produced a consolidated design: a Tauri 2 shell wrapping a Rust core (axum HTTP server + SQLite-backed library) and serving a single SPA that is consumed both by the host's webview and by remote LAN devices. No code exists yet beyond a placeholder `Cargo.toml` and empty `src/`.

Key product constraints captured from the user:
- LAN-only server, no auth (operator may expose via Cloudflare Tunnel externally — out of scope).
- Web UI served by the app (not just an API).
- Archives treated as single ROM entries, not extracted.
- No metadata/carátulas fetching — placeholders only, but titles must be readable.
- Ambiguous `.iso`/`.chd` → folder-name heuristic → generic fallback → manual reclassify.
- Tracking is a single `last_downloaded_at` per game (no downloads history table).
- No filesystem watcher — explicit "Re-scan" button.

## Goals / Non-Goals

**Goals:**
- Single binary (Tauri) that works out of the box on Windows (Linux/macOS later with same code).
- Clean separation: `core` (pure library logic, no I/O framework deps) → `server` (axum, depends on core) → `app` (Tauri, depends on both).
- One SPA codebase, two consumers (webview + remote browsers).
- Robust large-file downloads via HTTP range requests.
- SQLite persistence with auto-applied migrations.
- Sensible defaults; zero required configuration.

**Non-Goals:**
- Internet exposure / TLS / built-in auth (handled externally by operator).
- Filesystem watcher / live rescanning.
- ROM extraction from archives.
- Online metadata / box-art fetching.
- Cross-source deduplication (same file in two sources = two entries).
- Multi-user accounts or download-history tables.
- "Installed" state tracking — this is a manager, not an installer.

## Decisions

### D1. Workspace layout: three crates + `ui/`
```
kivotos/
├── Cargo.toml                 [workspace]
├── crates/
│   ├── core/                  (domain, sources, scanner, platform map, title cleaner, db) — no axum/tauri deps
│   ├── server/                (axum routes, streaming, embedded static) — depends on core
│   └── app/                   (Tauri binary: boots server thread + webview) — depends on server + core
└── ui/                        (SPA: Svelte or React + Vite + Tailwind)
```
**Rationale:** One-way dependency chain (`app → server → core`); `core` stays framework-agnostic and unit-testable. Avoids both "single file" anti-pattern and over-engineered layering.

### D2. Web framework: axum + tower-http
**Rationale:** Native HTTP range support via `tower_http::services::ServeFile`/`ServeDir` (or manual `Body::from_stream` for full control), integrates cleanly with Tokio, mainstream choice.

### D3. Persistence: SQLite via `rusqlite` + `refinery` migrations
**Rationale:** Single-file DB, no external server. `rusqlite` (synchronous) is simpler than `sqlx` for a low-concurrency read-heavy catalog; we wrap it behind an async-friendly `Arc<Mutex<Connection>>` (or `r2d2` pool) since writes are rare (only scans + completed downloads). Migrations embedded via `refinery` for reproducible schema.

### D4. Effective platform = `COALESCE(platform_override, platform_id)`
**Rationale:** Single nullable column supports manual reclassification without a separate mapping table; the original auto-detected value is preserved for reference.

### D5. SPA framework: SvelteKit (SPA mode) + TailwindCSS + TypeScript + Vite
**Rationale:** CocoonFE is React, but Svelte gives lighter output and simpler reactivity for a grid-heavy UI; either works. The build output (`ui/dist`) is embedded into `server` via `include_dir`. Final decision can be revisited at task time; design is framework-agnostic.

### D6. Static asset embedding: `include_dir` macro
**Rationale:** Compile-time inclusion of `ui/dist/*` into the server binary — true single binary, no external file lookups. SPA fallback handled in a custom route (catch-all returns `index.html`).

### D7. Admin gating: middleware checks `SocketAddr` is loopback
**Rationale:** Free, no token management, fits the trusted-LAN model. `ConnectInfo<SocketAddr>` extractor in axum; mutation routers are mounted under a `RequireLoopback` layer.

### D8. Download tracking on response completion
**Rationale:** Update `last_downloaded_at` only when the response stream ends without error. Implement via axum's response body wrapper that commits on `end`/`drop` only if no error occurred — avoids false positives on aborted downloads.

### D9. Title cleaning: pure function in `core::title`
**Rationale:** Trivially testable, deterministic. Regex-free where possible (a small parser handles parentheses/brackets and leading `NNNN - `); falls back to naive whitespace collapse.

### D10. Port default `7300`, data dir `~/.kivotos/` (or `%APPDATA%\kivotos` on Windows)
**Rationale:** Easy to remember, unlikely to collide.

## Risks / Trade-offs

| Risk | Impact | Mitigation |
|---|---|---|
| `rusqlite` + `Arc<Mutex>` could serialize under heavy concurrent reads | Low (catalog is read-heavy, scans are infrequent) | If contention appears, swap to `r2d2_sqlite` pool or `sqlx` without touching call sites (repo abstraction) |
| Tauri on Linux requires `webkit2gtk` system dep | Not a true static binary on Linux | Acceptable trade-off; Windows produces a single `.exe` |
| `.iso` heuristic by folder name is fragile | Mis-classifications | Fallback to generic `Console CD`; user can reclassify via UI; original auto-value preserved |
| No watcher means stale catalog between scans | Minor UX annoyance | "Re-scan" button is prominent; future phase can add `notify` watcher |
| Streaming + range correctness edge cases | Broken downloads for some clients | Reuse `tower_http::ServeFile` (battle-tested) where possible; add integration tests for `200`/`206`/multi-range |
| `last_downloaded_at` on completion is racy for parallel range requests | Slight timestamp drift | Acceptable for a personal manager; one row update is atomic |
| Cloudflare Tunnel exposure without app-level auth | Anyone with the tunnel URL can browse if CF Access is misconfigured | Document the trusted-LAN assumption clearly; Phase 5 can add optional token middleware |
