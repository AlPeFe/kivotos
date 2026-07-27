# AGENTS.md

Canonical commands for this workspace.

## UI

- Install deps: `npm --prefix ui install`
- Dev server: `npm --prefix ui run dev`
- Build SPA: `npm --prefix ui run build`

## Rust checks

- Check all crates + tests: `cargo check --workspace --tests`
- Run all tests: `cargo test --workspace`
- Build debug: `cargo build --workspace`
- Build release: `cargo build --release --workspace`

## Run

- Desktop app: `cargo run -p kivotos-app`
- Headless self-test: `cargo run -p kivotos-app -- --self-test`

## Notes

- Build the SPA (`ui/dist`) before running the app if you want the full UI.
- If `ui/dist` is missing, server falls back to a placeholder HTML page.
