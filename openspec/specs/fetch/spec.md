# fetch Specification

## Purpose
Fetching all remotes across all repositories (`jef fetch`).

## Requirements

### Requirement: Fetch and prune everywhere
The system SHALL run `git fetch --all --prune` in every repository in the target directory, printing each repository name before its fetch.

#### Scenario: Fetch
- **WHEN** the user runs `jef fetch`
- **THEN** every non-skipped repository is fetched with pruning

### Requirement: Parallel fetch
`jef fetch` SHALL accept the global `-j N` / `--jobs N` option, where N is a positive integer that defaults to the number of CPUs, and fetch up to N repositories concurrently. Per-repository output SHALL be printed in the normal repository order regardless of completion order, followed by the usual summary; the exit status SHALL be 3 if any repository failed. With N of 1 the output SHALL be unchanged. An N that is not a positive integer SHALL be a usage error with exit status 2.

#### Scenario: Ordered output
- **WHEN** the user runs `jef fetch -j 4`
- **THEN** the output equals that of `jef fetch -j 1` and the summary counts every repository

#### Scenario: Default job count
- **WHEN** the user runs `jef fetch` without `-j`
- **THEN** up to as many repositories as there are CPUs are fetched at once

#### Scenario: Invalid job count
- **WHEN** the user runs `jef fetch -j 0`
- **THEN** a usage error is printed and the exit status is 2

#### Scenario: One repository fails
- **WHEN** one repository's origin is unreachable and the user runs `jef fetch -j 2`
- **THEN** the summary reports one failure and the exit status is 3
