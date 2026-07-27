## ADDED Requirements

### Requirement: Grid/list mode toggle for browsing views
Library browsing views SHALL provide a user control to switch between grid and list presentation modes.

#### Scenario: Toggle on home view
- **WHEN** the user taps the view mode control on the home view
- **THEN** platform entries switch between grid and list layouts without navigating away

#### Scenario: Toggle on platform games view
- **WHEN** the user taps the view mode control on a platform page
- **THEN** game entries switch between grid and list layouts while preserving search/filter state

### Requirement: Grid density cap
In grid mode, platform/game cards SHALL render at a maximum of five columns per row on wide screens.

#### Scenario: Wide desktop viewport
- **WHEN** the viewport is wide enough for more than five cards
- **THEN** the layout caps at five cards per row

### Requirement: Persistent mode preference
The selected mode SHALL persist locally per view context so reloading the page restores the user choice.

#### Scenario: Reload preserves selection
- **WHEN** the user selects list mode and refreshes the page
- **THEN** the same view reloads in list mode
