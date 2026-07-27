## ADDED Requirements

### Requirement: Sources naming in primary navigation
The primary navigation SHALL label source-management entry points as `Sources` and SHALL NOT display the `local vault` subtitle.

#### Scenario: Navbar labels
- **WHEN** the user views the app navbar
- **THEN** navigation shows `Library` and `Sources` labels with no `local vault` subtitle

### Requirement: Prevent duplicate effective source registration
When adding a source path, the system SHALL normalize path forms and reject duplicate effective paths with a clear error.

#### Scenario: Equivalent UNC path duplicate
- **WHEN** a user adds a UNC path that is equivalent to an existing source (case/slash/trailing variations)
- **THEN** the request fails with a duplicate-path validation error and no additional source is created

### Requirement: Stable loading state during source and library refreshes
The UI SHALL avoid flickering or constant loading loops during source scans and library data refreshes.

#### Scenario: Scan then refresh
- **WHEN** a source scan completes and the UI reloads data
- **THEN** loading indicators settle to a final state and data remains visible without repeated loading flashes

#### Scenario: Search-driven updates
- **WHEN** the user types in search input
- **THEN** updates are debounced and do not trigger indefinite refresh cycles

### Requirement: Uncategorized display label
Items that are not classifiable to a known platform SHALL be presented to users with the display label `Sin categoria`.

#### Scenario: Unknown archive-style item
- **WHEN** a scanned item resolves to the unknown archive/general bucket
- **THEN** the platform label shown in UI is `Sin categoria`
