## MODIFIED Requirements

### Requirement: Summary
`jef migrate` SHALL end with the shared summary line "Summary: X done, Y failed, Z skipped in <duration>": done when the command succeeded (or would run in a dry run), skipped when the repository has no entry or is filtered out by `-b`, failed when the command exited non-zero. The counts and the duration SHALL follow target-discovery's summary requirements, including its rounding and its stable counts text.

#### Scenario: Mixed run
- **WHEN** one command succeeds, one fails and one repository has no entry
- **THEN** the summary shows "1 done, 1 failed, 1 skipped" and ends with " in " followed by the rounded run time
