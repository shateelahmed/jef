## Why

With more than one job, each repository's output is collected and printed when it finishes. stdout and stderr were collected separately and printed one after the other, so a command's errors and progress messages appeared after all of its normal output instead of where they happened.

## What Changes

- Collected output captures stdout and stderr through one pipe, so it keeps the order the command wrote it in. This applies to git commands and to the commands of `jef exec` and `jef migrate`.
- With `-j 1` nothing changes: output still streams straight to the terminal.

## Impact

- Specs: target-discovery (parallel output).
- Code: `src/out.rs` (`capture`), `src/git.rs`, `src/commands/{exec,migrate,pull,sync,merged}.rs`.
