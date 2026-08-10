## Why

Source scans run in the background without immediate visual feedback, so users can interpret the unchanged screen as an ignored action and trigger the same scan repeatedly. The Sources view needs an unmistakable in-progress state that builds trust and prevents duplicate requests while work is underway.

## What Changes

- Show an animated loading indicator and explicit scanning label while an individual source scan is in progress.
- Show equivalent progress feedback while all sources are being scanned.
- Disable conflicting scan controls for the duration of an active scan so repeated clicks cannot enqueue duplicate work from the UI.
- Replace the progress state with the existing scan summary on success, or clear it and surface the existing error treatment on failure.
- Add coverage for scan-state transitions and verify the production UI build before publishing the implementation release.

## Capabilities

### New Capabilities
- `scan-progress-feedback`: Defines visible scan activity, duplicate-action prevention, and terminal success/error behavior in source management.

### Modified Capabilities
- *(none)*

## Impact

- Affects scan action state and markup in `ui/src/views/Admin.svelte` plus supporting styles in `ui/src/app.css` if no suitable loader primitive already exists.
- Uses the current synchronous scan API contracts in `ui/src/api.ts`; no backend endpoint or persistence changes are expected.
- Adds frontend verification for individual and all-source scan interactions.
- Release publication follows implementation and successful workspace verification rather than proposal generation.
