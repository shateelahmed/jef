## MODIFIED Requirements
### Requirement: Status table
`jef status` SHALL print, after a banner (target directory, repositories, fetch), a header row and one row per repository with the columns Repository, Branch, Origin, Changes, Stashes and State, aligned to the widest value of each column. It SHALL change nothing in any repository and take no arguments.

#### Scenario: Clean repository
- **WHEN** `alpha` is on `main`, equal to `origin/main`, with no changes, stashes or operation in progress
- **THEN** its row shows `alpha`, `main`, `up to date`, `clean`, `-` and an empty State

#### Scenario: Skipped directories
- **WHEN** a directory is in `SKIP_DIRS` or is not a git repository
- **THEN** it has no row

### Requirement: Status fetch
Without `-f`/`--fetch`, `jef status` SHALL NOT contact any remote. With it, each repository SHALL run `git fetch --prune origin` before its row is computed; a failed fetch SHALL show `fetch failed` in red in its Origin column (the row is still computed from the existing refs otherwise) and make the command exit 3.

#### Scenario: Fetch shows new remote commits
- **WHEN** `origin/main` gained a commit since the last fetch and `jef status -f` is run
- **THEN** `alpha`'s Origin is `behind 1`, whereas without `-f` it would be `up to date`

#### Scenario: Fetch fails
- **WHEN** `alpha`'s origin is unreachable and `-f` is given
- **THEN** `alpha`'s Origin is `fetch failed`, the other rows are shown and the exit status is 3
