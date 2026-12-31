## MODIFIED Requirements

### Requirement: Confirmation, dry run and result
After the questions, `jef pr` SHALL list per repository what it will do and ask for confirmation (`--yes` skips it). `-n`/`--dry-run` SHALL show that plan and the commands it would run, then stop without pushing or creating anything. While creating it SHALL show the progress line labelled `requests created`, and end with `Summary: N created, F failed, S skipped in <duration>` (exit 3 when any failed); the duration follows target-discovery.

#### Scenario: Dry run
- **WHEN** the user runs `jef pr feature -n --title "Add login"`
- **THEN** the `gh`/`glab` commands are printed and nothing is pushed or created
