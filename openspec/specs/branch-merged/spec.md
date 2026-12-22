# branch-merged Specification

## Purpose
Listing, and optionally deleting, branches already merged into the default branch across all repositories (`jef merged [-l|-r] [-m <repos>] [-D [-n] [-y]]`).

## Requirements

### Requirement: List merged branches
`jef merged` SHALL fetch every selected repository (`git fetch --prune origin`) and list, per repository that has any, its merged local and remote (origin) branches as a bulleted block (see "Bulleted list format"). A repository with merged branches counts as done in the summary and one without as skipped.

#### Scenario: Base branch
- **WHEN** `origin/$DEFAULT_BRANCH` exists
- **THEN** it is the base, otherwise the local `$DEFAULT_BRANCH` is

#### Scenario: Ancestor-merged branches
- **WHEN** a repository has local branch `feat-a` and origin branch `feat-a`, both already contained in the default branch
- **THEN** both are listed under the repository

#### Scenario: Listed per repository
- **WHEN** repository `alpha` has merged local branches `feat-a` and `feat-b` and merged origin branch `feat-a`
- **THEN** the output has the lines `Total: 3 branches in 1 repository`, `alpha (3)`, `  local (2)`, `    - feat-a`, `    - feat-b`, `  remote (1)` and `    - origin/feat-a`

#### Scenario: Squash-merged branch
- **WHEN** a branch with its own commit was squash-merged into the default branch on origin
- **THEN** it is listed even though it is not an ancestor

#### Scenario: Unmerged branch
- **WHEN** a branch has commits that are not in the default branch
- **THEN** it is not listed

#### Scenario: Nothing merged
- **WHEN** no repository has merged branches
- **THEN** "No merged branches found" is printed and the exit status is 0

#### Scenario: No base branch
- **WHEN** neither `origin/$DEFAULT_BRANCH` nor `$DEFAULT_BRANCH` exists in a repository
- **THEN** a message is printed, the repository is skipped and nothing else happens to it

#### Scenario: Old git
- **WHEN** git is older than 2.38
- **THEN** a single notice is printed and only the ancestor test is used

### Requirement: Bulleted list format
Branch lists (the listing, the `--delete` plan, the dry run and the result) SHALL be bulleted blocks: the repository name with its branch count, an indented `local` and/or `remote` label with its count (only when that group has branches), then one `- <branch>` line per branch (remote ones prefixed `origin/`). Blocks are separated by a blank line and problems are indented under the name. The plan, dry run and result indent the blocks by 2. Each list starts with a `Total` line.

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

### Requirement: What counts as merged
A branch SHALL count as merged when it is an ancestor of the base, or when merging it into the base would change nothing (squash and rebase merges). `$DEFAULT_BRANCH`, `origin/HEAD` and origin's HEAD branch SHALL never be listed.

#### Scenario: Default branch never listed
- **WHEN** a repository has the default branch and origin's HEAD branch
- **THEN** neither is listed

### Requirement: Fetch failure
A repository whose fetch fails SHALL be reported as failed (exit status 3), its remote branches SHALL NOT be examined, and its local branches SHALL still be.

#### Scenario: Unreachable origin
- **WHEN** a repository's origin cannot be fetched
- **THEN** "Could not fetch origin" is printed, its local merged branches are still listed and the summary counts it as failed

### Requirement: Scope flags
`-l`/`--local` SHALL restrict the command to local branches and `-r`/`--remote` to remote branches. Neither flag, or both, SHALL mean both.

#### Scenario: Local only
- **WHEN** the user runs `jef merged -l`
- **THEN** only `local:` lines are printed

#### Scenario: Remote only
- **WHEN** the user runs `jef merged -r`
- **THEN** only `remote:` lines are printed

### Requirement: Checked-out branch is kept
A merged branch that is checked out in any worktree (the main one or an added one) SHALL be listed with the note `(checked out, kept)` and SHALL NOT be deleted locally. The command SHALL NOT switch branches.

#### Scenario: Checked out
- **WHEN** a repository is on a merged branch `feat` and the user runs `jef merged -D -y`
- **THEN** `feat` is kept, still checked out, and the other merged branches are deleted

#### Scenario: Other worktree
- **WHEN** merged branch `feat` is checked out in a second worktree of the repository
- **THEN** it is marked `(checked out, kept)` and not deleted

### Requirement: Delete merged branches
`-D`/`--delete` SHALL print a plan and ask `Delete N branches in M repositories? [y/N]`, counting only branches that will be deleted (not kept ones). Only `y`, `Y` or `yes` SHALL proceed; else "Aborted. Nothing was deleted." and exit 1. Without a terminal and without `-y`: "Not running in a terminal. Re-run with --yes to delete. Nothing was deleted." and exit 2. Nothing deletable: no question.

#### Scenario: Deletion commands
- **WHEN** the deletion is confirmed
- **THEN** local branches are deleted with `git update-ref -d` and the remote branches of a repository with a single leased `git push origin --delete`, and a failed deletion marks the repository failed

#### Scenario: Declined
- **WHEN** the user answers `n`
- **THEN** nothing is deleted and the exit status is 1

#### Scenario: Accepted
- **WHEN** the user answers `y`
- **THEN** the merged local and remote branches are deleted and the usual summary is printed

#### Scenario: No terminal
- **WHEN** `jef merged -D` runs with stdin not a terminal and without `-y`
- **THEN** the exit status is 2 and nothing is deleted

#### Scenario: Yes flag
- **WHEN** the user runs `jef merged -D -y`
- **THEN** the plan is printed, no question is asked and the branches are deleted

#### Scenario: Scope respected
- **WHEN** the user runs `jef merged -D -l -y`
- **THEN** only local branches are deleted and origin is left untouched

#### Scenario: Count excludes kept branches
- **WHEN** one branch is deletable and another is kept
- **THEN** the question says `Delete 1 branch in 1 repository?`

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

### Requirement: Dry run
With `-D`, `-n`/`--dry-run` SHALL print "Would delete these merged branches:" followed by the same bulleted blocks as the listing (indented by 2, problems under the repository name, checked-out branches marked `(checked out, kept)`), never prompt (even with `-y`) and change nothing. It SHALL NOT print per-branch "Would delete" lines or "Working directory" headers. A repository with deletable branches counts as done, one with a failed fetch as failed, others as skipped.

#### Scenario: Dry run with yes
- **WHEN** the user runs `jef merged -D -n -y` and `alpha` has merged branch `feat` locally and on origin
- **THEN** the output has `Would delete these merged branches:`, `  Total: 2 branches in 1 repository`, `  alpha (2)`, `    local (1)`, `      - feat`, `    remote (1)`, `      - origin/feat`, no question is asked and no branch is removed

### Requirement: Protected branches
`protected_branches` (an array of branch names or glob patterns) SHALL list branches that are never listed or deleted, locally or on origin; `default_branch` and origin's HEAD branch are always protected. Patterns match branch names only. A value that is not an array of strings SHALL be a configuration error naming `protected_branches` (exit 1). The banner SHALL show `Protected: <entries joined by ", ">`, or `Protected: default branch only` when it is empty or unset.

#### Scenario: Names and patterns
- **WHEN** `protected_branches = ["dev", "release/*"]` and a repository has merged branches `dev`, `release/1.0` and `feat`
- **THEN** only `feat` is listed and deleted, and the banner shows `Protected: dev, release/*`

#### Scenario: No expansion
- **WHEN** `protected_branches = ["qa*"]` and the current directory contains a file `qa-file`
- **THEN** a branch `qa-two` is still protected

#### Scenario: Default branch always protected
- **WHEN** `default_branch = "main"` and `protected_branches` is unset
- **THEN** `main` is never listed or deleted and the banner shows `Protected: default branch only`

#### Scenario: Space separated list rejected
- **WHEN** `protected_branches = "dev qa"` (a string instead of an array) and the user runs `jef merged -D -y`
- **THEN** the configuration error names `protected_branches`, the exit status is 1 and nothing is deleted

### Requirement: Branches without own commits
A merged branch whose tip is on the first-parent history of the base SHALL be listed with the note `(no commits, kept)` and SHALL NOT be deleted, unless `--delete` is combined with the long-only flag `--include-empty`. Only branches that are ancestors of the base SHALL be checked; squash and rebase merged branches are never empty.

#### Scenario: Empty branch kept
- **WHEN** branch `empty` was just created from the default branch and the user runs `jef merged -D -y`
- **THEN** it is shown as `(no commits, kept)` and not deleted

#### Scenario: Include empty
- **WHEN** the user runs `jef merged -D -y --include-empty`
- **THEN** the branch without commits is deleted too

#### Scenario: Squash merged
- **WHEN** a branch with its own commit was squash-merged
- **THEN** it is not treated as empty

### Requirement: Compare-and-delete
Deletion SHALL only remove a branch that still points at the commit recorded by the scan. Local branches SHALL be deleted with `git update-ref -d <ref> <sha>`; the remote branches of a repository with one `git push --delete` carrying `--force-with-lease=<ref>:<sha>` per branch, then `git ls-remote` SHALL tell which are gone. A moved branch SHALL be kept with the yellow note `(changed since scan, kept)` and not counted as failed.

#### Scenario: Pushed after the scan
- **WHEN** somebody pushes to origin branch `feat` after the scan and the user confirms
- **THEN** `origin/feat` is kept, marked `(changed since scan, kept)`, the other branches are deleted and the exit status is 0

#### Scenario: Local branch moved
- **WHEN** a local branch gets a new commit after the scan
- **THEN** it is kept and marked `(changed since scan, kept)`

### Requirement: Counts when deleting
In the `--delete` plan and the dry run, every count (the `Total` line, the repository's and each group's) SHALL include only branches that will be deleted; in the deletion result, only branches that were deleted. Kept, changed and undeletable branches SHALL still be listed with their notes but not counted; a repository or group with none counted has no count and such a repository is not in the total.

#### Scenario: Kept branches not counted when deleting
- **WHEN** `alpha` has a merged branch `feat` that is checked out and another merged branch `old`, and the user runs `jef merged -D -y`
- **THEN** the plan and the result show `  Total: 1 branch in 1 repository`, `  alpha (1)` and `    local (1)`, with both branches listed and `feat` marked `(checked out, kept)`

### Requirement: Retry refused remote deletions
When the batch `git push --delete` leaves remote branches on origin at their scanned commit, each SHALL be retried with its own leased push, so one refused branch does not keep the others.

#### Scenario: Server refuses one branch
- **WHEN** origin rejects any push that deletes `locked`, and `one` is also merged on origin
- **THEN** `origin/one` is deleted and only `origin/locked` is marked `(could not delete)`

### Requirement: Parallel scan
`jef merged` SHALL scan repositories concurrently with the global `-j`/`--jobs N` option, where N is a positive integer that defaults to the number of CPUs. Each repository's result SHALL be printed in the normal repository order regardless of completion order, and the listed branches and summary SHALL be the same for any N.

#### Scenario: Default job count
- **WHEN** `jef merged` is run without `-j`
- **THEN** up to as many repositories as there are CPUs are scanned at once

#### Scenario: Same output for any job count
- **WHEN** `jef merged -j 2` and `jef merged -j 1` are run on the same repositories
- **THEN** the output is identical

#### Scenario: Invalid job count
- **WHEN** `jef merged -j 0` is run
- **THEN** a usage error is printed and the exit status is 2
