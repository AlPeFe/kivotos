## Context

`Admin.svelte` awaits the existing scan endpoints directly. During that wait the view retains its normal appearance, tracks no active scan, and leaves every scan button enabled. Only completion produces feedback, which makes long scans appear inactive and allows duplicate clicks. The API already exposes all lifecycle boundaries needed by the UI, so this can remain a frontend-only state change.

## Goals / Non-Goals

**Goals:**
- Give immediate, accessible visual feedback from scan request start through completion.
- Identify whether one source or all sources are being scanned.
- Prevent duplicate and conflicting scan submissions while scan work is active.
- Preserve current completion summaries, error handling, and post-scan source refresh.

**Non-Goals:**
- Reporting file-level progress, percentages, elapsed time, or server-side job status.
- Moving scans to a queue or changing scan API response shapes.
- Persisting scan state across navigation, reloads, or application restarts.
- Publishing a release before the implementation and verification tasks are complete.

## Decisions

### D1. Model active scan scope as one local state value

Store the active scope as `null`, a source identifier, or an all-sources marker rather than independent booleans. This makes concurrent scan states unrepresentable and lets markup derive global and row-level busy states consistently.

Alternative considered: one boolean per button. Rejected because multiple flags can drift into contradictory states and complicate disabling conflicting controls.

### D2. Treat scans as mutually exclusive in the Sources view

Disable all scan controls while either an individual or all-source request is active. The initiating control displays a spinner and context-specific text while non-initiating controls remain disabled without claiming that their own source is being scanned.

Alternative considered: permit scans of different sources concurrently. Rejected because it does not address accidental repeated work reliably and could increase filesystem and database contention without an explicit concurrency design.

### D3. Keep progress indeterminate and colocated with the initiating action

Use a compact CSS spinner plus text such as `Scanning...` in the active button, with an accessible busy indication on the relevant source region or aggregate control. The endpoint returns only after completion and exposes no intermediate counts, so a determinate progress bar would imply precision the application does not have.

Alternative considered: a page-blocking overlay. Rejected because it hides useful source context and overstates the impact of a background operation.

### D4. Clear active state in `finally`

Set the active scope before awaiting the request and reset it in a `finally` block after success, refresh failure, or scan failure. Existing success summary and error surfaces remain the terminal feedback mechanisms.

Alternative considered: clear state only in success and error branches. Rejected because future early returns or refresh errors could leave controls permanently disabled.

## Risks / Trade-offs

- [A scan request outlives navigation away from the view] -> State is intentionally view-local; returning to the page does not claim knowledge unavailable from the server.
- [The post-scan `load()` temporarily replaces source content with the page loading state] -> Keep the scan state active through refresh and clear it only after the full operation settles.
- [Spinner motion affects motion-sensitive users] -> Use a simple low-intensity animation and disable animation under `prefers-reduced-motion` while retaining the text label.
- [Mutual exclusion is stricter than backend capability] -> Prefer predictable duplicate prevention now; server-side job concurrency remains outside this change.
