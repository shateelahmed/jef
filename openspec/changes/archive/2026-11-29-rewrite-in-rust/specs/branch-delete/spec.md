## MODIFIED Requirements

### Requirement: Optional remote deletion
When `-r`/`--remote` is given, the system SHALL delete the branch from `origin` where it exists, unless it is the remote's default (HEAD) branch. `--delete-remote-branch` is an alias of `--remote`.

#### Scenario: Remote deletion
- **WHEN** `origin` has `feature-x` and the user passes `-r`
- **THEN** `feature-x` is deleted from origin and "local & remote deleted" (or "remote deleted") is reported

#### Scenario: Alias
- **WHEN** the user passes `--delete-remote-branch` instead of `--remote`
- **THEN** the behaviour is identical to `--remote`

#### Scenario: Protect remote default branch
- **WHEN** the branch to delete is origin's HEAD branch
- **THEN** it is not deleted and a message says it is the default branch

### Requirement: Delete local branch
The system SHALL force-delete the given local branch in each repository where it exists, first switching to `default_branch` from the configuration if the branch is currently checked out. When the branch is checked out and `default_branch` is not set, the command SHALL print "default_branch is not set in <config path>", exit 1 and leave that repository's branch in place.

#### Scenario: Branch checked out
- **WHEN** a repository is on `feature-x` and `default_branch = "main"`
- **THEN** it switches to `main` and deletes `feature-x`

#### Scenario: Cannot leave branch
- **WHEN** switching to the default branch fails
- **THEN** a message is printed, the local branch is kept, and the remote branch is not deleted for that repository

#### Scenario: Default branch not set
- **WHEN** a repository is on `feature-x` and `default_branch` is not set
- **THEN** "default_branch is not set in <config path>" is printed, the command exits 1 and `feature-x` is kept
