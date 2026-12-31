# Design

## Context

Summaries come from `summary_line`/`finish` in `src/ui/report.rs`; `merged -D` and `jef pr` build their own summary lines. The counts text must stay stable for `contains` checks.

## Decisions

- **Timing lives in `Context`.** A `Clock` records an `Instant` in a `Cell`; `Context::elapsed()` returns the working time. `Context::confirm` (used by delete, merged, pr, rebase, stash clear and sync) and `Context::exclude_wait` (the checkout picker and `jef pr` questions) restart it after the answer, so time at a prompt is not counted. A process-wide clock was rejected because tests and repeated dispatches observe it inconsistently.
- **Formatting is pure and shared.** `format_duration(Duration)` rounds whole milliseconds: under ten seconds to one decimal place, whole seconds under a minute, then minutes with zero-padded seconds, and hours when needed. Carries move into the next unit. `merged -D` and `jef pr` use the same function in their own lines.
- **Only the summary changes.** The counts prefix is unchanged; whole-line matches break, as noted in the CHANGELOG. Parallel-vs-sequential tests ignore the timing suffix through `assert_same_output` in `tests/common`.

## Risks / Trade-offs

- [Elapsed time makes exact-output tests brittle] → Tests compare everything except the suffix.
- [Waiting at a prompt inflates the time] → The clock restarts after each prompt; a unit test simulates a 30-second wait.
