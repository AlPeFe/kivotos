## ADDED Requirements

### Requirement: Single web codebase, two consumers

The Web UI SHALL be a single SPA built once and consumed in two contexts: (a) the Tauri webview on the host, and (b) any browser on a remote LAN device. Both MUST consume the same HTTP API; there SHALL be no separate UI build per context.

#### Scenario: Host opens the app
- **WHEN** the user launches the Tauri binary
- **THEN** the embedded webview loads the same SPA that remote devices load over HTTP

#### Scenario: Phone browses the library
- **WHEN** a phone opens `http://<host-ip>:7300`
- **THEN** the same SPA loads and works identically, except admin controls are hidden (see Admin gating)

---

### Requirement: Platform-first browsing

The home view SHALL present a grid of platform "tiles" (one per platform that has at least one indexed game). Each tile MUST show: the platform display name, the accent color as a background/strip, a placeholder glyph (e.g. first letter or platform icon), and the game count. Clicking a tile MUST open the game grid for that platform.

#### Scenario: Platforms with games appear
- **WHEN** the catalog has games under GBA, DS, and 3DS
- **THEN** the home view shows exactly three platform tiles, each labeled and colored per the platform definition

#### Scenario: Empty platforms are hidden
- **WHEN** a platform exists in the mapping but has zero indexed games
- **THEN** it does not appear on the home view

---

### Requirement: Game grid with readable titles

Selecting a platform SHALL show a grid/list of its games. Each entry MUST show the cleaned `display_title` prominently (large enough to be legible on mobile), the file size in human units (MiB/GiB), and a small placeholder thumbnail using the platform accent color + first letter of the title. A "downloaded before" indicator SHALL be shown when `last_downloaded_at` is non-null.

#### Scenario: List games
- **WHEN** the user opens the Nintendo DS platform
- **THEN** a grid of all DS games appears, each with title, size, and placeholder thumbnail

#### Scenario: Search within platform
- **WHEN** the user types "mario" in the search box
- **THEN** the grid filters to games whose `display_title` contains "mario" (case-insensitive)

---

### Requirement: Game detail with download button

Clicking a game SHALL open a detail view showing: full title, original filename, file size, platform (with reclassify dropdown when admin), `last_downloaded_at` (formatted as relative time or "never"), and a prominent **Download** button. The Download button MUST be a direct link to `GET /api/roms/:id/download` so the browser uses its native download manager (which handles resume/range automatically for most clients).

#### Scenario: Download from detail view
- **WHEN** the user clicks Download on a game
- **THEN** the browser initiates a download from `/api/roms/:id/download` with the original filename as `Content-Disposition` filename

#### Scenario: Show last download time
- **WHEN** a game was last downloaded 3 days ago
- **THEN** the detail view shows "Last downloaded 3 days ago"; if never downloaded, it shows "Not downloaded yet"

---

### Requirement: Admin gating by localhost detection

The SPA SHALL call `GET /api/session` (or similar) on load, which MUST return `{ is_admin: <bool> }` based on whether the request originated from localhost. When `is_admin` is false, the UI MUST hide: the "Add folder" control, "Re-scan" buttons, and the platform reclassify dropdown. They SHALL not be rendered when the request is from a non-admin.

#### Scenario: Admin sees controls
- **WHEN** the SPA loads in the Tauri webview (localhost)
- **THEN** the "Add folder", "Re-scan", and reclassify controls are visible and functional

#### Scenario: Remote user does not see admin controls
- **WHEN** the SPA loads on a phone over LAN
- **THEN** the admin controls are not rendered

---

### Requirement: Add folder and rescan flows

The admin panel SHALL expose an "Add source" form (path input + optional label + kind selector) and a "Re-scan" action (per-source or "scan all"). Scanning MUST show a non-blocking progress indicator and SHALL refresh the platform/game lists on completion.

#### Scenario: Add and scan
- **WHEN** the admin submits a new source path and triggers a scan
- **THEN** the source appears in the sources list, a scan runs, and on completion the home view reflects any newly discovered platforms/games

#### Scenario: Validation error surfaced
- **WHEN** the admin submits a non-existent path
- **THEN** the form shows the server's error message inline and does not add the source

---

### Requirement: Mobile-first responsive layout

The layout SHALL be designed mobile-first: tiles and grids MUST reflow gracefully from one column on phones to multiple columns on tablets/desktops. Touch targets MUST be at least 44px. The detail view's Download button SHALL be full-width on mobile.

#### Scenario: Phone layout
- **WHEN** the SPA loads on a 375px-wide phone
- **THEN** platform tiles stack into a single column and game tiles show 1–2 per row

#### Scenario: Desktop layout
- **WHEN** the SPA loads in a 1280px-wide window
- **THEN** platform tiles show 4–6 per row and game tiles show 5–8 per row
