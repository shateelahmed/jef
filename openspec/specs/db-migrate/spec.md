# db-migrate Specification

## Purpose
Running each repository's configured command (typically its database migration, e.g. via `docker exec`) non-interactively across all repositories (`jef migrate [-n] [-j N] [-b BRANCH]`), configured by the `[migrate]` table of the TOML config file.

## Requirements

### Requirement: Configured command per repository
`jef migrate` SHALL read the `[migrate]` table of the configuration file, whose keys are repository directory names and whose values are shell command strings. Each command SHALL run with `sh -c` on Unix or `cmd /C` on Windows, from inside the named repository. Repositories without an entry SHALL be skipped silently and count as skipped.

#### Scenario: Run in the repository
- **WHEN** the configuration has `[migrate] alpha = "echo ran > migrated.txt"` and `jef migrate` runs
- **THEN** `migrated.txt` is created in the `alpha` repository, "Running: echo ran > migrated.txt" is printed and `alpha` counts as done

#### Scenario: No entry
- **WHEN** a repository has no entry
- **THEN** it is skipped without output

#### Scenario: Shell syntax
- **WHEN** a command contains `&&`, redirects or quotes
- **THEN** it is interpreted by the shell

#### Scenario: Semicolon inside quotes
- **WHEN** the entry is `alpha = "sh -c 'echo one; echo two'"`
- **THEN** it is one command and both echoes run in `alpha`

### Requirement: Non-interactive commands
`jef migrate` SHALL run every command with stdin redirected from the null device, with or without `-j`, so commands run non-interactively (for example `docker exec <container> ...` without `-it`) and a command that waits for input fails instead of hanging.

#### Scenario: Docker exec
- **WHEN** the entry for `alpha` is `docker exec alpha-app php artisan migrate --force`
- **THEN** `docker` is run with those arguments, its stdin is not a terminal and its exit status decides done or failed

#### Scenario: Command reads input
- **WHEN** a command reads from stdin while `jef migrate` is given input
- **THEN** the command reads end of input, and fails if it needs an answer

### Requirement: Configuration errors
If the `[migrate]` table is missing or empty, `jef migrate` SHALL print "no [migrate] table in <config path>" with a hint on how to add it, and exit 1. Invalid TOML SHALL print the parse error and exit 1. An entry with an empty command SHALL print "Invalid [migrate] entry for '<name>'" and exit 2 before anything runs. An entry naming no git repository of the target directory (or one in `skip_dirs`) SHALL print a warning and be ignored.

#### Scenario: Unset
- **WHEN** the configuration has no `[migrate]` table
- **THEN** "no [migrate] table in <config path>" and a hint are printed and the exit status is 1

#### Scenario: Malformed or duplicate entry
- **WHEN** an entry is `alpha = ""`
- **THEN** "Invalid [migrate] entry for 'alpha'" is printed, nothing runs and the exit status is 2
- **AND WHEN** the same key appears twice in the `[migrate]` table (a TOML duplicate key)
- **THEN** the TOML parse error is printed, nothing runs and the exit status is 1

#### Scenario: Unknown repository
- **WHEN** an entry names `nosuch` which is not a repository
- **THEN** a warning is printed and the other entries still run

### Requirement: Failures do not stop the run
When a command exits non-zero, `jef migrate` SHALL print "Migration failed in <repository> (exit N)", count the repository as failed and continue. The exit status SHALL be 3 if any repository failed.

#### Scenario: Failing command
- **WHEN** the command of `alpha` exits 7 and `beta` has a working command
- **THEN** "Migration failed in alpha (exit 7)" is printed, `beta` still runs and the exit status is 3

### Requirement: Dry run
`jef migrate` SHALL accept `-n`/`--dry-run`: it prints "Would run: <command>" per repository with an entry, runs nothing, counts it as done and shows "Dry run: true" in the banner.

#### Scenario: Dry run
- **WHEN** the user runs `jef migrate -n`
- **THEN** "Would run: <command>" is printed and no command is executed

### Requirement: Branch filter
`jef migrate` SHALL accept `-b`/`--branch BRANCH` (a valid branch name, else exit 2): repositories that do not have BRANCH checked out print "on <current>, not <BRANCH>. skipping..." and count as skipped. The banner shows "Branch filter: <BRANCH>" (or "any").

#### Scenario: Other branch
- **WHEN** `beta` has `feat` checked out and the user runs `jef migrate -b main`
- **THEN** `beta` prints "on feat, not main. skipping..." and its command does not run

### Requirement: Parallel jobs
`jef migrate` SHALL accept the global `-j`/`--jobs N` option (positive integer, default 1, else exit 2), given before or after the command. With N above 1 up to N repositories run at once, and their output is printed in repository order when all are done.

#### Scenario: Same result as sequential
- **WHEN** the same `[migrate]` table runs with `-j 2` and with `-j 1`
- **THEN** the output (apart from the "Jobs" line), summary and exit status are identical

### Requirement: Summary
`jef migrate` SHALL end with "Summary: X done, Y failed, Z skipped": done when the command succeeded (or would run in a dry run), skipped when the repository has no entry or is filtered out by `-b`, failed when the command exited non-zero.

#### Scenario: Mixed run
- **WHEN** one command succeeds, one fails and one repository has no entry
- **THEN** the summary reads "1 done, 1 failed, 1 skipped"
