## MODIFIED Requirements

### Requirement: Summary in branches
With `--delete`, the summary SHALL count branches, not repositories: `Summary: N deleted, F could not be deleted, K kept` after deleting and `Summary: N to delete, K kept` in the dry run, where kept counts kept and changed branches. When fetches failed, `, R repositories could not be fetched` SHALL follow. Every summary line SHALL end with ` in <duration>`. The exit status SHALL be 3 when a branch could not be deleted or a fetch failed, else 0. The listing keeps the repository summary.

#### Scenario: Some branches refused
- **WHEN** 77 merged branches are deleted, origin refuses 2 and 3 are checked out
- **THEN** the output ends with `Summary: 77 deleted, 2 could not be deleted, 3 kept in <duration>` and the exit status is 3

#### Scenario: Dry run summary
- **WHEN** the user runs `jef merged -D -n` with 4 deletable branches and 1 kept
- **THEN** the output ends with `Summary: 4 to delete, 1 kept in <duration>` and the exit status is 0
