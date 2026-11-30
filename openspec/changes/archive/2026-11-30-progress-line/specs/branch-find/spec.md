## MODIFIED Requirements

### Requirement: Progress indicator
While remote lookups run, `jef find` SHALL show the shared progress line (see target-discovery) on stderr when stderr is a terminal, updated as repositories start and finish and cleared before the table is printed. When stderr is not a terminal no progress is written.

#### Scenario: Spinner
- **WHEN** remote lookups are in progress and stderr is a terminal
- **THEN** a progress line such as `⠙ [████████░░░░░░░░░░░░] 2/5 web` is shown and is cleared before the table appears

#### Scenario: Redirected stderr
- **WHEN** the user runs `jef find feature-x 2>/dev/null`
- **THEN** no progress text is written and the table is printed on stdout
