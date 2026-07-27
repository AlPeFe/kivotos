## ADDED Requirements

### Requirement: Tauri shell hosts server and webview

The desktop application SHALL be a Tauri 2 binary whose `main.rs` spawns the embedded HTTP server (axum) on a Tokio runtime in a background thread, then opens the Tauri webview pointed at `http://localhost:<port>`. The server MUST run for the lifetime of the app and SHALL be shut down when the app exits.

#### Scenario: App launch
- **WHEN** the user runs the kivotos binary
- **THEN** the HTTP server binds to `0.0.0.0:<port>` and the webview opens at `http://localhost:<port>` showing the SPA

#### Scenario: App shutdown stops server
- **WHEN** the user closes the app window
- **THEN** the HTTP server shuts down gracefully (in-flight downloads may be aborted; this is acceptable)

---

### Requirement: Startup banner with LAN URL and QR

On startup the binary SHALL print to stdout/log: the bound port, the resolved LAN URL(s) (`http://<host-ip>:<port>`), and an ASCII (or in-webview rendered) QR code pointing at the primary LAN URL, so the user can scan it from a phone.

#### Scenario: Print LAN URL
- **WHEN** the server starts on port 7300 with host LAN IP `192.168.1.50`
- **THEN** the startup banner includes `http://192.168.1.50:7300` and a QR encoding that URL

#### Scenario: Multiple interfaces
- **WHEN** the host has multiple non-loopback IP addresses
- **THEN** the banner lists each LAN URL; the QR encodes the first non-loopback IPv4

---

### Requirement: Configuration via file and environment

The shell SHALL read configuration (port, data directory, log level) from a config file in the user data directory, with environment variable overrides (`KIVOTOS_PORT`, `KIVOTOS_DATA_DIR`, `KIVOTOS_LOG`). Defaults MUST be sensible and require zero configuration.

#### Scenario: Default config works out of the box
- **WHEN** the user runs the binary with no config file and no env vars
- **THEN** the app uses port `7300`, data dir `~/.kivotos/` (or OS equivalent), and log level `info`

#### Scenario: Env override
- **WHEN** `KIVOTOS_PORT=8080` is set in the environment
- **THEN** the server binds to port `8080` regardless of the config file

---

### Requirement: System tray (optional convenience)

The app SHALL provide a system tray icon with at minimum an "Open" action (re-focuses/opens the webview) and a "Quit" action. Closing the main window MAY optionally minimize to tray instead of exiting, depending on user preference (default: exit).

#### Scenario: Tray Quit
- **WHEN** the user selects "Quit" from the tray menu
- **THEN** the app shuts down completely (server + window)

#### Scenario: Tray Open
- **WHEN** the user selects "Open" from the tray menu
- **THEN** the webview is brought to the foreground
