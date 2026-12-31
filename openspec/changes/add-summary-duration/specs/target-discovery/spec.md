## MODIFIED Requirements

### Requirement: End-of-run summary
The checkout, compare, delete, exec, fetch, merge, merged, migrate, pr, pull, push, rebase, stash and sync commands SHALL end with a summary line; `find`, `status`, `which`, `config` and `completions` SHALL NOT. The shared summary line is "Summary: X done, Y failed, Z skipped in <duration>"; `merged -D` and `pr` use their own counts wording from their specs. Colour SHALL come only from the standard variables, so the line is plain when output is not a terminal.

#### Scenario: Outcome meanings
- **WHEN** a repository's git operation succeeds (or, with `--dry-run`, would be performed)
- **THEN** it counts as done; a failed git command or failed checkout counts as failed; a repository where the operation does not apply (for example the branch is absent) counts as skipped

#### Scenario: Mixed outcome
- **WHEN** `jef push feat` runs over three repositories and only one has `feat`
- **THEN** the last line begins with "Summary: 1 done, 0 failed, 2 skipped in " followed by the rounded working time

#### Scenario: Commands without a summary
- **WHEN** the user runs `jef find <branch>`, `jef status`, `jef which`, `jef config show` or `jef completions bash`
- **THEN** no summary line is printed

## ADDED Requirements

### Requirement: Summary duration format
`<duration>` SHALL be rounded to what is useful to read: under ten seconds to one decimal place (`0.4s`, `1.2s`), from ten seconds to under a minute to whole seconds (`12s`), and from a minute to minutes and zero-padded seconds (`2m 05s`), adding hours when needed (`1h 02m 03s`). Rounding SHALL carry into the next unit, so 59.6 seconds is `1m 00s`. The counts text SHALL remain the start of the line.

#### Scenario: Sub-second run
- **WHEN** a command that prints a summary finishes in 0.4 seconds
- **THEN** its summary line ends with "in 0.4s"

#### Scenario: Minutes
- **WHEN** a command that prints a summary takes 125 seconds
- **THEN** its summary line ends with "in 2m 05s"

#### Scenario: Carried rounding
- **WHEN** a command that prints a summary takes 59.6 seconds
- **THEN** its summary line ends with "in 1m 00s"

#### Scenario: Counts text stays stable
- **WHEN** a test or script looks for "Summary: 2 done, 0 failed, 0 skipped"
- **THEN** that text is still the start of the summary line

### Requirement: Summary time excludes waits for the user
`<duration>` SHALL be the run's working time from its start until the summary is printed. Time spent waiting for answers to confirmation prompts, the repository picker and `jef pr` questions SHALL NOT count: the clock restarts when the answer arrives.

#### Scenario: Waiting at a prompt
- **WHEN** the user waits 30 seconds at "Delete? [y/N]" and then answers yes
- **THEN** the summary's duration does not include the wait
