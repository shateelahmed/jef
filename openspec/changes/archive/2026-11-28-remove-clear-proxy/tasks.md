## 1. Code
- [x] 1.1 Remove lib/clear-proxy.sh, its sourcing, `cli_accepts_proxy` and the -c/--clear-proxy handling in lib/cli.sh
- [x] 1.2 Remove `cli_accepts_proxy`, the "Clear proxy:" banner line and the clear-proxy sourcing from every command

## 2. Tests and docs
- [x] 2.1 Remove the proxy tests and "Clear proxy" assertions; add tests that -c/--clear-proxy is unknown and that git sees HTTPS_PROXY unchanged
- [x] 2.2 README.md and the target-discovery Purpose line: remove every mention of -c/--clear-proxy and proxy clearing
