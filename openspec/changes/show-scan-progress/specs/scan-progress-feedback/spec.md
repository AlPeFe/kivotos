## ADDED Requirements

### Requirement: Immediate individual scan feedback
The Sources UI SHALL visibly identify an individual source scan as in progress from submission until the scan and subsequent source refresh settle.

#### Scenario: Individual scan begins
- **WHEN** an administrator activates `Re-scan` for a source
- **THEN** that source action immediately shows an indeterminate loader and a textual scanning state

#### Scenario: Individual scan remains active through refresh
- **WHEN** the scan endpoint succeeds and source data is being refreshed
- **THEN** the scanning state remains visible until the refresh settles

### Requirement: Immediate all-source scan feedback
The Sources UI SHALL visibly identify an all-source scan as in progress from submission until the scan and subsequent source refresh settle.

#### Scenario: Scan all begins
- **WHEN** an administrator activates `Scan all`
- **THEN** the aggregate action immediately shows an indeterminate loader and a textual scanning state

### Requirement: Duplicate scan action prevention
The Sources UI MUST prevent additional individual or all-source scan submissions while a scan action is active.

#### Scenario: Repeated initiating action
- **WHEN** a scan is already active and the user attempts to activate its initiating control again
- **THEN** no additional scan request is submitted

#### Scenario: Conflicting scan action
- **WHEN** any individual or all-source scan is active
- **THEN** all other scan controls are disabled until the active operation settles

### Requirement: Accessible scan status
The Sources UI SHALL communicate active scan status without relying only on animation or color.

#### Scenario: Assistive technology reads active scan
- **WHEN** a scan is in progress
- **THEN** the relevant control or region exposes a busy state and a textual scanning label

#### Scenario: Reduced motion preference
- **WHEN** the user prefers reduced motion and a scan is active
- **THEN** textual scan status remains visible without requiring spinner animation

### Requirement: Scan terminal states
The Sources UI SHALL clear active scan feedback after the operation settles and SHALL present the existing success summary or error feedback as applicable.

#### Scenario: Successful scan settles
- **WHEN** a scan and source refresh complete successfully
- **THEN** scan controls are re-enabled and the scan completion summary is shown

#### Scenario: Failed scan settles
- **WHEN** a scan request or subsequent refresh fails
- **THEN** scan controls are re-enabled, the active loader is removed, and an error is shown
