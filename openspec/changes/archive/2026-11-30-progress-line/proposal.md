## Why

Only `find`, `merged` and `sync` showed progress, as a plain "N/M repositories" line, and only with more than one job. Every other command gave no sign of life while it worked through the repositories, which is unsettling on a slow network.

## What Changes

- Every command that works through repositories shows a progress line on stderr while it runs: a spinner, a bar, "N/M" and the repositories being worked on, for example `⠹ [██████░░░░░░░░░░░░░░] 3/10 api, web`. It shows with one job (`-j 1`) as well as with several.
- The line is never mixed into the output: it is cleared before jef prints and drawn again after, and hidden while a command writes to the terminal itself (streamed git, `exec`, `migrate`) and while a question is asked.
- It is drawn only when stderr is a terminal and `TERM` is not `dumb`. A new global option `--no-progress` turns it off.

## Impact

- Specs: target-discovery (progress line, `--no-progress`), branch-find (its progress requirement now points to the shared one).
- Code: `src/ui/progress.rs` (new), `src/parallel.rs`, `src/out.rs`, `src/git.rs`, `src/commands/{exec,migrate,find,merged,sync}.rs`, `src/ui/{confirm,picker}.rs`, `src/cli.rs`, `src/main.rs`.
