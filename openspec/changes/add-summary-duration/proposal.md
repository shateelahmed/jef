# Proposal

## Why

A summary says how many repositories succeeded, failed or were skipped, but not how long the run took. Without the elapsed time it is hard to see what changing `-j` (or anything else) gains.

## What Changes

- Every command that ends with a summary line appends the run's working time, for example `Summary: 4 done, 0 failed, 0 skipped in 1.2s`. `jef merged -D` and `jef pr` do the same in their own summary lines.
- The time excludes waiting at confirmation prompts, the repository picker and `jef pr` questions. It is rounded: tenths under ten seconds (`0.4s`, `1.2s`), whole seconds under a minute (`12s`), then `2m 05s` (or `1h 02m 03s`); rounding carries (`59.6s` is `1m 00s`).
- The counts text at the start of the line is unchanged, so `contains` checks keep working. Scripts that match a whole summary line will break; the CHANGELOG says so.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `target-discovery`: the End-of-run summary now has the duration; timing and its rounding are specified.
- `db-migrate`: the Summary requirement uses the shared line.
- `branch-merged`: the branch-summary line of `-D` includes the duration.
- `branch-pull-request`: the request summary line includes the duration.

## Impact

- Affected commands: checkout, compare, delete, exec, fetch, merge, merged, migrate, pr, pull, push, rebase, stash and sync.
- Out of scope: per-repository timings, commands with no summary, new flags, changed counts or colours.
- Code: `src/ui/report.rs`, `src/context.rs`, `src/commands/*.rs`; tests in `src/context.rs`, `src/ui/report.rs` and `tests/`; README and CHANGELOG.
