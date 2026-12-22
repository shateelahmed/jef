## MODIFIED Requirements

### Requirement: Bulleted list format
Branch lists (the listing, the `--delete` plan, the dry run and the result) SHALL be bulleted blocks: the repository name with its branch count, an indented `local` and/or `remote` label with its count (only when that group has branches), then one `- <branch>` line per branch (remote ones prefixed `origin/`). Blocks are separated by a blank line and problems are indented under the name. The plan, dry run and result indent the blocks by 2. Each list starts with a `Total` line. In the plan and the dry run, every count (the `Total` line, the repository's and each group's) SHALL include only branches that will be deleted; in the deletion result, only branches that were deleted. Branches that are kept, changed since the scan or could not be deleted are still listed with their notes but not counted, and a repository or group with none counted has no count; such a repository is not counted in the total.

#### Scenario: Colours
- **WHEN** stdout is a terminal and `NO_COLOR` is unset
- **THEN** names, labels, branches and the checked-out note use green, magenta, cyan and yellow; piped output contains no escape codes

#### Scenario: Plain text when piped
- **WHEN** stdout is not a terminal or `NO_COLOR` is set
- **THEN** the same lines are printed without escape codes; on a terminal the repository name is green, the labels magenta, the branch names cyan and notes yellow (red for `(could not delete)`)

#### Scenario: Counts
- **WHEN** repository `alpha` shows two local and one remote branch
- **THEN** its lines are `alpha (3)`, `  local (2)` and `  remote (1)`; each count has the colour of the name or label it follows; in the listing, branches noted as kept are counted

#### Scenario: Total line
- **WHEN** branches are shown in 2 repositories, 4 in all
- **THEN** the list starts with `Total: 4 branches in 2 repositories` (`Total: 1 branch in 1 repository` for one), indented like the blocks; the listing prints it before the first block, the other lists directly under their header

#### Scenario: Repository with only a problem
- **WHEN** a repository shows only a problem such as "Could not fetch origin" and no branches
- **THEN** its name has no count and it is not counted in the total

#### Scenario: Nothing to show
- **WHEN** no branches are shown
- **THEN** no `Total` line is printed

#### Scenario: Kept branches not counted when deleting
- **WHEN** `alpha` has a merged branch `feat` that is checked out and another merged branch `old`, and the user runs `jef merged -D -y`
- **THEN** the plan and the result show `  Total: 1 branch in 1 repository`, `  alpha (1)` and `    local (1)`, with both branches listed and `feat` marked `(checked out, kept)`

### Requirement: Deletion result list
After deleting, `jef merged -D` SHALL print "Deleted merged branches:" followed by the plan's blocks: deleted branches plainly, the checked-out branch marked `(checked out, kept)` and branches that could not be deleted marked `(could not delete)`, with git's error output indented below. It SHALL NOT print per-branch "Deleted ..." lines.

#### Scenario: Deleted list
- **WHEN** the user runs `jef merged -D -y`, `alpha` has merged branch `feat` locally and on origin and `beta` has merged origin branch `other`
- **THEN** after "Deleted merged branches:" the output shows `  Total: 3 branches in 2 repositories`, `  alpha (2)`, `    local (1)`, `      - feat`, `    remote (1)`, `      - origin/feat`, then `  beta (1)`, `    remote (1)`, `      - origin/other`

#### Scenario: Remote refuses
- **WHEN** origin rejects the deletion in `alpha`
- **THEN** `      - origin/feat (could not delete)` is shown, the repository counts as failed and the exit status is 3

#### Scenario: One branch refused
- **WHEN** origin refuses to delete `origin/locked` (rejecting any push that includes it) and `origin/one` and `origin/two` are also merged
- **THEN** `origin/one` and `origin/two` are deleted, `      - origin/locked (could not delete)` is shown with the server's message below it, the counts say 2 branches, the repository counts as failed and the exit status is 3

### Requirement: Compare-and-delete
Deletion SHALL only remove a branch that still points at the commit recorded by the scan. Local branches SHALL be deleted with `git update-ref -d <ref> <sha>`; the remote branches of a repository with one `git push --delete` carrying `--force-with-lease=<ref>:<sha>` per branch, then `git ls-remote` SHALL tell which are gone, and each branch still on origin at its scanned commit SHALL be retried with its own leased push so that one refused branch does not keep the others. A moved branch SHALL be kept with the yellow note `(changed since scan, kept)` and not counted as failed.

#### Scenario: Pushed after the scan
- **WHEN** somebody pushes to origin branch `feat` after the scan and the user confirms
- **THEN** `origin/feat` is kept, marked `(changed since scan, kept)`, the other branches are deleted and the exit status is 0

#### Scenario: Local branch moved
- **WHEN** a local branch gets a new commit after the scan
- **THEN** it is kept and marked `(changed since scan, kept)`
