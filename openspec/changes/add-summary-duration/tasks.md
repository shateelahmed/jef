# Tasks

## 1. Implementation

- [x] 1.1 `ui::report`: `format_duration`; append ` in <duration>` to `summary_line`
- [x] 1.2 `Context`: working time, restarted after prompts (`confirm`, `exclude_wait`), passed to every command with a summary
- [x] 1.3 `merged -D` and `jef pr` summaries append the duration through the shared formatter
- [x] 1.4 Unit tests: formatting boundaries and prefix, prompt wait excluded; CLI test for a timed summary; parallel output comparisons ignore the suffix

## 2. Specs and docs

- [x] 2.1 Delta specs: target-discovery, db-migrate, branch-merged, branch-pull-request
- [x] 2.2 README, CHANGELOG (including the whole-line matching break)

## 3. Verification

- [x] 3.1 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `openspec validate --all --strict`
