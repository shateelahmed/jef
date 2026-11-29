## 1. Implementation

- [x] 1.1 Add `out::capture`, which runs a command with stdout and stderr on one pipe
- [x] 1.2 Use it for buffered git output (`Git::run`, `Git::output_combined`) and for `exec` and `migrate`
- [x] 1.3 Unit test for `capture`; integration test for `jef exec -j 2`
