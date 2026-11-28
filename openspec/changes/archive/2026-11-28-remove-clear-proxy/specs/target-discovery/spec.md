## REMOVED Requirements
### Requirement: Optional proxy clearing
**Reason**: Unused, incomplete (misses `ALL_PROXY` and git's `http.proxy`) and replaceable by `env -u`.
**Migration**: Run `env -u HTTP_PROXY -u HTTPS_PROXY -u http_proxy -u https_proxy jef <command>` (or a shell alias) instead of `jef <command> -c`.

## ADDED Requirements
### Requirement: Proxy environment left as is
No jef command SHALL change the proxy variables (`HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`, upper and lower case) or offer an option to; git runs with the environment it was started with. `-c` and `--clear-proxy` SHALL be unknown options (exit 2) for every command.

#### Scenario: Proxy kept
- **WHEN** `HTTPS_PROXY` is set and `jef fetch` is run
- **THEN** git runs with `HTTPS_PROXY` unchanged

#### Scenario: Removed flag
- **WHEN** `jef fetch -c` or `jef fetch --clear-proxy` is run
- **THEN** an unknown-option usage error is printed and the command exits 2
