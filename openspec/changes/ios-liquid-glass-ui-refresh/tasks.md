## 1. Navigation and terminology updates

- [x] 1.1 Update navbar labels to `Library` and `Sources`; remove `local vault` subtitle from `ui/src/App.svelte`
- [x] 1.2 Update view title/copy from `Admin` to `Sources` in `ui/src/views/Admin.svelte` and related UI strings

## 2. View mode support (grid/list)

- [x] 2.1 Add a reusable view-mode toggle control with `grid` and `list` states in the UI layer
- [x] 2.2 Implement local persistence of selected mode per view context (home/platform) using `localStorage`
- [x] 2.3 Apply list-mode rendering/styles for home platform entries and platform game entries
- [x] 2.4 Enforce max 5 columns in grid mode on large viewports for both home and platform grids

## 3. Platform and game card redesign

- [x] 3.1 Replace current tile internals with a shared iOS-notification-style card layout (aligned icon area, title, metadata)
- [x] 3.2 Refine badge/icon treatment so platform identity appears centered and visually balanced in each card
- [x] 3.3 Improve text hierarchy and spacing tokens for titles/meta to guarantee readability in dark mode

## 4. Motion and animated background refinement

- [x] 4.1 Reduce hover/press/entrance motion amplitude and timings to subtle iOS-like transitions
- [x] 4.2 Replace current forced hover effects with softer material response (highlight + shadow shift)
- [x] 4.3 Add slow progressive ambient background animation with long-duration keyframes and low movement range

## 5. Source flow hardening and uncategorized labeling

- [x] 5.1 Ensure unknown/general archive bucket displays as `Sin categoria` in platform labels and UI views
- [x] 5.2 Harden backend source add flow to reject normalized duplicate effective paths (including UNC variants)
- [x] 5.3 Surface duplicate-path validation errors clearly in Sources UI
- [x] 5.4 Stabilize loading state transitions to prevent flicker/loop behavior after scans and search updates

## 6. Validation

- [x] 6.1 Build SPA and verify no accessibility/type/build regressions (`npm --prefix ui run build`)
- [x] 6.2 Run Rust checks for server/core behavior impacted by source dedupe logic (`cargo check --workspace --tests`)
- [ ] 6.3 Perform manual smoke checks for: navbar labels, grid/list toggle, max-5 grid, card alignment, subtle hover, slow animated background, and stable loading behavior
