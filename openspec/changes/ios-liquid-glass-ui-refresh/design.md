## Context

The application already has a functional dark liquid-glass pass, but users still report low readability, visual inconsistency between cards, and interaction motion that feels too exaggerated. There are also UX issues around source management and loading stability that reduce trust in the library view. This change focuses on UI coherence, iOS-like interaction behavior, and source flow hardening without changing product scope.

## Goals / Non-Goals

**Goals:**
- Deliver a cohesive iOS-inspired dark liquid-glass visual system across navigation, cards, lists, and admin/sources views.
- Improve readability via stronger foreground/background contrast and consistent spacing hierarchy.
- Introduce grid/list switching in library views, with predictable behavior and max 5 items per row in grid mode.
- Replace current platform card internals with a notification-like structure and aligned icon/badge treatment.
- Reduce motion intensity (hover, tilt, shimmer, entrance) to subtle iOS-like transitions.
- Add slow, progressive ambient background animation that remains unobtrusive.
- Replace `Admin` naming with `Sources` in navigation and key UI headings.
- Harden source workflows to prevent duplicate effective paths and avoid unstable refresh/loading loops.

**Non-Goals:**
- No new metadata scraping, cover art provider integration, or online image downloads.
- No change to trusted-LAN authorization model.
- No redesign of backend API surface beyond source dedupe handling/messages.
- No introduction of third-party full icon packs with restrictive licensing.

## Decisions

### D1. Introduce a reusable card layout primitive for platform/game tiles
Use a consistent internal card structure (`header strip`, `icon capsule`, `title`, `meta`) with explicit alignment and spacing tokens in CSS.

Rationale: Current cards drift visually because each view composes internal elements ad hoc. A single primitive keeps layout coherent.

Alternative considered: Keep per-view markup and tune classes individually. Rejected due to repeated regressions and inconsistency.

### D2. Add view mode state (`grid` | `list`) in UI with local persistence
Store mode per view key in `localStorage` and provide a two-state segmented control.

Rationale: Users need quick density switching. Local persistence avoids API/schema changes.

Alternative considered: Server-side preference persistence. Rejected as unnecessary complexity for local-first single-user usage.

### D3. Constrain grid density to max 5 cards per row
Update responsive grid templates so large screens cap at five cards in the affected views.

Rationale: Prevents tiny cards and readability loss on wide displays.

Alternative considered: Dynamic autosize grid. Rejected for unpredictability and testing complexity.

### D4. Use icon-like platform identifiers from local vector/text assets only
Use in-repo icon treatment (lightweight inline SVG or stable monogram fallback) per platform key.

Rationale: Keeps binary self-contained and legally safe while improving identity.

Alternative considered: Fetch official logos online at runtime. Rejected because it adds network dependency and inconsistent branding assets.

### D5. Replace aggressive hover transform with iOS-like material response
Reduce tilt/translation and rely on subtle highlight, soft shadow shift, and active press scale.

Rationale: iOS interaction language is restrained; over-rotation breaks coherence.

Alternative considered: Keep current 3D tilt with reduced numbers only. Rejected because the interaction style itself feels non-native.

### D6. Add low-frequency ambient background animation
Animate existing radial gradients/orbs with long-duration keyframes and minimal travel distance.

Rationale: Adds dynamism without stealing focus or causing motion fatigue.

Alternative considered: No animation. Rejected because user asked explicitly for progressive motion.

### D7. Harden source add flow with path normalization + duplicate detection + stable frontend loading states
Backend normalizes path strings and rejects equivalent duplicates. Frontend limits unnecessary reload loops by gating reactive fetch triggers and consolidating async state transitions.

Rationale: Prevents duplicate source confusion and visual loading limbo.

Alternative considered: Allow duplicates and merge only in UI. Rejected because DB/source semantics should be authoritative.

## Risks / Trade-offs

- Motion too subtle may feel static -> tune with shared variables and verify against user feedback.
- Dark contrast increases could look harsh -> use translucent layers and softened highlights, not pure black/white.
- List mode adds branch complexity in views -> centralize rendering classes and keep mode state minimal.
- Local icon approach may be less brand-accurate than official logos -> prioritize consistency and offline reliability.
- Additional CSS tokens can drift over time -> document token intent in `app.css` and reuse shared utilities.
