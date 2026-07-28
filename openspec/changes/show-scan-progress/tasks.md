## 1. Scan State

- [x] 1.1 Add a single active-scan scope state to `Admin.svelte` that distinguishes no scan, one source, and all sources.
- [x] 1.2 Set and clear active scan state around both scan request flows, including source refresh and every failure path.
- [x] 1.3 Guard and disable individual and all-source scan controls while any scan is active to prevent duplicate submissions.

## 2. Progress Presentation

- [x] 2.1 Render an indeterminate loader and contextual `Scanning...` text in the initiating individual or all-source control.
- [x] 2.2 Expose textual and semantic busy status for assistive technology without marking inactive sources as actively scanning.
- [x] 2.3 Add or reuse loader styling with a `prefers-reduced-motion` fallback while preserving the existing visual system.

## 3. Verification

- [x] 3.1 Add focused frontend tests for individual scan, scan-all, duplicate prevention, success, error, and refresh lifecycle states where the current test setup permits.
- [x] 3.2 Run the UI production build and relevant workspace checks, then manually verify scan feedback on desktop and mobile-width layouts.

## 4. Release

- [x] 4.1 Inspect repository versioning, tags, release conventions, and final implementation diff to select the next release version and notes.
- [x] 4.2 Commit and push the completed implementation if required by the repository release flow, then create the GitHub release with the verified artifacts or build outputs.
