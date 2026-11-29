## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Protected branches
The `protected_branches` configuration key, an array of branch names or glob patterns, SHALL list branches that are never listed or deleted, locally or on origin. The default branch (`default_branch`) and origin's HEAD branch SHALL always be protected, even when `protected_branches` is unset. Patterns SHALL be matched against branch names only and SHALL NOT be expanded against files in the current directory. A `protected_branches` value that is not an array of strings SHALL be a configuration error naming `protected_branches` (exit 1). The banner SHALL show `Protected: <entries joined by ", ">` or `Protected: default branch only` when the array is empty or unset.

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

## REMOVED Requirements

### Requirement: Repository filter
**Reason**: `-m`/`--repo` is a global option of every repository command, `merged` included, with the rules in target-discovery "Repository filter". The `SKIP_DIRS` wording is replaced by `skip_dirs` there.
**Migration**: None needed.

### Requirement: Repeatable list flags
**Reason**: `-m` is a global option now (see target-discovery "Repository filter"), so the per-command list-flag parser rule no longer applies.
**Migration**: None needed.
