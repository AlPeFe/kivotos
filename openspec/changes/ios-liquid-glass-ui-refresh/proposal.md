## Why

The current UI still feels inconsistent and hard to read in key views, and interaction states feel too aggressive instead of refined. We need a cohesive iOS-inspired dark liquid-glass presentation plus targeted UX fixes for source management and library browsing.

## What Changes

- Rename navigation label from `Admin` to `Sources` and remove the `local vault` subtitle from the navbar.
- Add a library view toggle (grid/list) and enforce max 5 cards per row in grid mode.
- Redesign platform/game cards to a more iOS-notification-style glass card layout with improved alignment, spacing, and typography contrast.
- Replace generic platform badges with icon-like console identifiers that feel native to the liquid-glass style.
- Make hover/press interactions more subtle and iOS-like (less tilt, softer depth transitions).
- Add slow animated ambient background motion that remains unobtrusive and does not hurt readability.
- Ensure uncategorized items are labeled `Sin categoria` instead of `Archives`.
- Fix source UX bug patterns: prevent duplicate effective source entries and stop unstable loading/refresh loops while browsing.

## Capabilities

### New Capabilities
- `ios-liquid-glass-ui`: Defines visual system, motion language, card layout behavior, contrast rules, and iOS-inspired interaction requirements.
- `library-view-modes`: Defines grid/list toggle behavior, default mode, per-view persistence, and responsive limits (including 5-per-row max in grid).
- `source-management-ux-hardening`: Defines source naming/labels in UI, deduplication behavior, and stable loading states in source/library flows.

### Modified Capabilities
- *(none)*

## Impact

- Affected UI files under `ui/src/` (`App.svelte`, `app.css`, `views/Home.svelte`, `views/Platform.svelte`, `views/Admin.svelte`, shared visual helpers/components).
- Potential API/DTO touchpoints only if needed for view mode persistence or source dedupe messaging.
- Backend source add flow may require stricter normalization and user-facing duplicate error handling in `crates/server/src/routes/admin.rs`.
- Additional frontend tests/smoke checks for loading stability, mode toggle behavior, and responsive layout.
