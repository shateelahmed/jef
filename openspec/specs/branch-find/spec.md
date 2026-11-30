# branch-find Specification

## Purpose
Reporting where a branch exists, locally and on origin, across all repositories (`jef find <branch>`).

## Requirements

### Requirement: Existence table
The system SHALL print a bordered table with one row per repository showing a green ✔ or red ✘ for whether the branch exists locally and on `origin`, with column widths sized to the content.

#### Scenario: Mixed presence
- **WHEN** `api` has `feature-x` locally only and `web` has it locally and remotely
- **THEN** the table shows `api` ✔/✘ and `web` ✔/✔

### Requirement: Progress indicator
While remote lookups run, `jef find` SHALL show the shared progress line (see target-discovery) on stderr when stderr is a terminal, updated as repositories start and finish and cleared before the table is printed. When stderr is not a terminal no progress is written.

#### Scenario: Spinner
- **WHEN** remote lookups are in progress and stderr is a terminal
- **THEN** a progress line such as `⠙ [████████░░░░░░░░░░░░] 2/5 web` is shown and is cleared before the table appears

#### Scenario: Redirected stderr
- **WHEN** the user runs `jef find feature-x 2>/dev/null`
- **THEN** no progress text is written and the table is printed on stdout

### Requirement: Parallel lookup
`jef find` SHALL accept the global `-j N` / `--jobs N` option, where N is a positive integer that defaults to the number of CPUs, and look up up to N repositories concurrently. The table rows SHALL be in the normal repository order and the output SHALL equal that with N of 1. An N that is not a positive integer SHALL be a usage error with exit status 2.

#### Scenario: Ordered table
- **WHEN** the user runs `jef find -j 4 feature-x`
- **THEN** the table is identical to the one printed with `-j 1`

#### Scenario: Invalid job count
- **WHEN** the user runs `jef find -j abc feature-x`
- **THEN** a usage error is printed and the exit status is 2
