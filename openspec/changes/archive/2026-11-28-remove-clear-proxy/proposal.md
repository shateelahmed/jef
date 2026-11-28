## Why
`-c`/`--clear-proxy` unsets the proxy variables for one run. It is not used, it misses `ALL_PROXY` and git's own `http.proxy`, and the same is done without jef by `env -u HTTPS_PROXY ... jef fetch`. It adds an option, a banner line and tests to eleven commands.

## What Changes
- **BREAKING** `-c`/`--clear-proxy` is removed from every command that had it: delete, fetch, find, merge, merged, pull, push, rebase, status and sync. Passing it is now an unknown option (exit 2).
- The "Clear proxy:" banner line and the "Cleared proxy" message are gone; lib/clear-proxy.sh and the `cli_accepts_proxy` support in lib/cli.sh are removed.
- jef never changes the proxy variables: git sees the environment as it is.

## Affected commands
- delete, fetch, find, merge, merged, pull, push, rebase, status, sync; lib/cli.sh; README.md; tests.

## Out of scope
- Any replacement proxy handling.
