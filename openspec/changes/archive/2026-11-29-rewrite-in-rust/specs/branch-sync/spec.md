## MODIFIED Requirements

### Requirement: Repository selection and parallel jobs
`-m`/`--repo REPOS` (comma or space separated, repeatable) SHALL limit the run and the summary to the named repositories; an unknown name SHALL exit 2 before any change. The global `-j`/`--jobs N` option SHALL cap the number of repositories processed at once; it defaults to the number of CPUs.

#### Scenario: Only named repositories
- **WHEN** `jef sync -y -m alpha` is run
- **THEN** only `alpha` is synced and summarised

#### Scenario: Unknown repository
- **WHEN** `-m alpha,nosuch` is given
- **THEN** `nosuch` is reported as unknown and the command exits 2

#### Scenario: Default job count
- **WHEN** `jef sync -y` is run without `-j`
- **THEN** up to as many repositories as there are CPUs are processed at once

#### Scenario: Jobs
- **WHEN** `-j 1` is given
- **THEN** repositories are processed one at a time with the same results as the default

### Requirement: Sync every local branch with the default branch
`jef sync` SHALL, in each repository, pull the local `default_branch` from the configuration, then for every other local branch (alphabetically, branches listed in `protected_branches` included) pull it from `origin` when it exists there, merge the default branch into it (`-r`/`--rebase`: rebase it) and push it only when it differs from `origin/<branch>` (`--force-with-lease` when rebasing). A branch not on `origin` is synced locally only. No positional arguments. When `default_branch` is not set, the command SHALL print "default_branch is not set in <config path>" and exit 1.

#### Scenario: Merge mode
- **WHEN** `jef sync -y` is run and `alpha` has branch `feat` on `origin` and the default branch has new commits on `origin`
- **THEN** the default branch is fast-forwarded, `feat` is pulled from `origin`, the default branch is merged into it and `feat` is pushed so that `origin/feat` equals the local `feat`

#### Scenario: Rebase mode
- **WHEN** `jef sync -r -y` is run and `feat` is behind the default branch
- **THEN** `feat` is rebased onto the default branch and pushed with `--force-with-lease`, and `origin/feat` equals the local `feat`

#### Scenario: Local-only branch
- **WHEN** a local branch does not exist on `origin`
- **THEN** the default branch is merged (or rebased) into it locally, nothing is pulled or pushed for it and the summary says "local only"

#### Scenario: Protected branch
- **WHEN** a local branch such as `dev` is listed in `protected_branches`
- **THEN** it is synced like any other branch

#### Scenario: Nothing to do
- **WHEN** every branch already contains the default branch and equals its `origin` branch
- **THEN** nothing is pushed, the summary says "up to date" and the repository counts as skipped

#### Scenario: Default branch not configured
- **WHEN** `default_branch` is not set in the configuration
- **THEN** "default_branch is not set in <config path>" is printed and the command exits 1

#### Scenario: Repository without the default branch
- **WHEN** a repository has no local default branch
- **THEN** it is listed as "no <default>, skipped", is not touched and counts as skipped

### Requirement: Listed by the dispatcher
The `jef` command list shown by `jef help`, `jef -h` and `jef --help` SHALL include `sync` with its description.

#### Scenario: Command list
- **WHEN** `jef --help` is run
- **THEN** `sync` is listed with its description
