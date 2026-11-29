# branch-status Specification

## Purpose
Showing which branch each repository currently has checked out (`jef which`).

## Requirements

### Requirement: Current branch table
The system SHALL print a borderless table aligned to its content, with the header row `Repository  Branch` followed by one row per repository with its current branch. The target directory SHALL NOT be a row; the banner shows it.

#### Scenario: Listing
- **WHEN** `api` is on `main` and `web` is on `develop`
- **THEN** the output has the header `Repository  Branch`, then the rows `api` with `main` and `web` with `develop`, with no border characters

#### Scenario: Skipped and non-repo directories
- **WHEN** a child is listed in `skip_dirs` or is not a git repository
- **THEN** it does not appear in the table
