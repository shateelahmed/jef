## ADDED Requirements

### Requirement: Status parallel collection
`jef status` SHALL accept the global `-j N` / `--jobs N` option, a positive integer that defaults to the number of CPUs, limiting how many repositories are read (and fetched, with `-f`) at once. Rows SHALL be printed in repository order and the output SHALL be the same for any N. An N that is not a positive integer SHALL be a usage error with exit status 2.

#### Scenario: Same output for any job count
- **WHEN** `jef status -j 3` and `jef status -j 1` are run on the same repositories
- **THEN** the two outputs are identical

#### Scenario: Default job count
- **WHEN** `jef status` is run without `-j`
- **THEN** up to as many repositories as there are CPUs are read at once

#### Scenario: Invalid job count
- **WHEN** `jef status -j 0` is run
- **THEN** a usage error is printed and the exit status is 2
