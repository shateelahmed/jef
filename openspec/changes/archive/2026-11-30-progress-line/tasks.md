## 1. Implementation

- [x] 1.1 `ui::progress`: spinner, bar, count and running repositories on stderr; `write_stdout`, `suspend`, `--no-progress`
- [x] 1.2 `Parallel::run` shows it for every run (streaming and buffered); drop `with_progress`
- [x] 1.3 Route streamed stdout through it; suspend it around inherited stdio, `confirm` and the picker
- [x] 1.4 Unit tests for the line; integration test for `--no-progress`
- [x] 1.5 README
