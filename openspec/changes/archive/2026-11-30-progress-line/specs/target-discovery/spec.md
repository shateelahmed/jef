## ADDED Requirements

### Requirement: Progress line
While a command works through the repositories, the system SHALL show one progress line on stderr: a spinner, a 20-cell bar, "N/M" (repositories finished and in this run) and the names of the repositories being worked on, cut to the terminal width so it never wraps. It SHALL be shown with one job as well as with several, and only when stderr is a terminal, `TERM` is not `dumb` and the global option `--no-progress` is not given.

#### Scenario: Progress on a terminal
- **WHEN** `jef status` runs on a terminal with 10 repositories, 3 finished and `api` and `web` in progress
- **THEN** stderr shows a line like `⠹ [██████░░░░░░░░░░░░░░] 3/10 api, web` that is gone when the table is printed

#### Scenario: Not a terminal
- **WHEN** stderr is redirected to a file or a pipe
- **THEN** no progress text is written

#### Scenario: Turned off
- **WHEN** the user runs `jef status --no-progress` on a terminal
- **THEN** no progress line is shown

### Requirement: Progress line stays out of the output
The progress line SHALL never be mixed into the output. It SHALL be cleared before jef writes to stdout and drawn again only after a complete line; hidden while a child process writes to the terminal itself (streamed git output, `jef exec`, `jef migrate`) and while a question or the repository picker is shown; and removed when the run ends.

#### Scenario: Streamed output
- **WHEN** `jef exec -j 1 'git fetch'` runs on a terminal
- **THEN** the progress line is hidden while git writes and each repository's header and output appear unbroken

#### Scenario: Question
- **WHEN** `jef delete feature-x` asks for confirmation on a terminal
- **THEN** the question is shown without a progress line on it
