## ADDED Requirements

### Requirement: Collected output keeps its order
When a repository's output is collected to be printed later (more than one job), the system SHALL capture each command's stdout and stderr together, so the printed text keeps the order the command wrote it in. With one job, output SHALL stream straight to the terminal as before.

#### Scenario: Errors stay where they happened
- **WHEN** `jef exec -j 2 'echo one; echo two >&2; echo three'` is run
- **THEN** each repository's header is followed by `one`, `two` and `three` in that order
