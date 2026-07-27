## ADDED Requirements

### Requirement: Cohesive iOS-inspired dark liquid-glass visual language
The UI SHALL apply a coherent iOS-inspired dark liquid-glass system across navigation and content surfaces, including consistent spacing, translucency, border treatment, and readable typography contrast.

#### Scenario: Navbar and content separation
- **WHEN** the app loads any main view
- **THEN** the navigation area and content area are visually separated by consistent spacing and/or divider treatment while preserving the glass style

#### Scenario: Readability in dark mode
- **WHEN** text is rendered over glass backgrounds
- **THEN** primary and secondary text maintain sufficient contrast for comfortable reading in all main views

### Requirement: iOS-style card composition for platform and game entries
Platform and game entries SHALL use a shared card composition inspired by iOS notification cards, with aligned icon/badge area, title block, and metadata block.

#### Scenario: Card interior alignment
- **WHEN** platform tiles are shown on the home screen
- **THEN** badge/icon, title, and metadata are consistently aligned with shared spacing tokens

#### Scenario: Card consistency across views
- **WHEN** the user switches between home and platform views
- **THEN** cards keep the same structural language while adapting density for context

### Requirement: Subtle iOS-like interaction motion
Hover, focus, active, and entrance animations SHALL be subtle and restrained, avoiding exaggerated tilt or forced shimmer while preserving clear affordance.

#### Scenario: Hover interaction on desktop
- **WHEN** the pointer hovers a card
- **THEN** the card responds with a mild material/light shift and minimal translation/scale change

#### Scenario: Press interaction
- **WHEN** the user presses a tappable card or button
- **THEN** the control applies a short, subtle pressed state and returns smoothly on release

### Requirement: Slow progressive ambient background animation
The app background SHALL include a slow, progressive ambient animation that adds movement without distracting from content.

#### Scenario: Ambient animation while browsing
- **WHEN** the user remains on a page for several seconds
- **THEN** background gradients/orbs move gradually with low amplitude and no abrupt transitions
