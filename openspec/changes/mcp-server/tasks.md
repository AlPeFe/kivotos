# Tasks

- [x] Add `rmcp` + `schemars` dependencies to `kivotos-server`.
- [x] Create `routes/mcp.rs` with `KivotosMcp` service and 10 tools.
- [x] Mount `/mcp` router segment with loopback guard in `build_router`.
- [x] Integration tests in `tests/mcp.rs` (handshake, tool round-trip, loopback
      rejection).
- [x] `cargo check --workspace --tests` and `cargo test --workspace` pass.
- [x] Document the endpoint in README.
