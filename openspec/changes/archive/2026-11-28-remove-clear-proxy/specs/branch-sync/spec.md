## MODIFIED Requirements
### Requirement: Repository selection and parallel jobs
`-m`/`--repo REPOS` (comma or space separated, repeatable) SHALL limit the run and the summary to the named repositories; an unknown name SHALL exit 2 before any change. `-j`/`--jobs N` SHALL cap the number of repositories processed at once; without it all selected repositories run at once.

#### Scenario: Only named repositories
- **WHEN** `jef sync -y -m alpha` is run
- **THEN** only `alpha` is synced and summarised

#### Scenario: Unknown repository
- **WHEN** `-m alpha,nosuch` is given
- **THEN** `nosuch` is reported as unknown and the command exits 2

#### Scenario: Jobs
- **WHEN** `-j 1` is given
- **THEN** repositories are processed one at a time with the same results as the default
