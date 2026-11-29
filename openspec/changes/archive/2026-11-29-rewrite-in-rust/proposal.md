## Why
jef is about 4,300 lines of bash installed by copying scripts into `~/.jef`. It cannot be shipped as a package (Homebrew, apt, Windows package managers), it is tied to bash 3.2 quirks, and Windows is out of reach. A single Rust binary per platform can be released on GitHub and installed with one command everywhere.

## What Changes
- **BREAKING** jef becomes one Rust binary, `jef`, with subcommands. The `jef-<command>` scripts, `lib/`, `install.sh`, `uninstall.sh` and `uninstall-scrippy.sh` are removed. The bash version stays on the `bash` branch.
- **BREAKING** Configuration moves from `~/.jef/.env` to a TOML file in the user's config directory; `jef config init` imports an existing `.env` once. `MIGRATE_CMDS` becomes a `[migrate]` table.
- **BREAKING** Help, usage and option errors come from clap. `-d`, `-m` and `-j` are global options accepted by every command.
- **BREAKING** `jef stash` actions become subcommands: `stash [push]`, `stash pop`, `stash clear`, `stash list`.
- **BREAKING** `-j` defaults to the number of CPUs for commands that only read or fetch (fetch, find, status, merged, sync) and to 1 elsewhere. Output is always in repository order.
- `jef which` uses the borderless table of `jef status`; the find spinner is replaced by a progress line on stderr (terminal only).
- `exec`/`migrate` shell strings run with `sh -c` on Unix and `cmd /C` on Windows.
- New: `jef completions <shell>`, `jef config path|show|edit|init`, `jef --version`.
- Releases: GitHub Actions (cargo-dist) builds macOS, Linux and Windows archives with shell and PowerShell installers on `v*` tags. CI runs fmt, clippy and tests on all three platforms.
- Every other behaviour (what each command does, its plan, prompts, dry runs, summaries and exit codes) is kept as specified today.

## Affected commands
- All commands; installation.

## Out of scope
- Homebrew tap, .deb/apt repository, Scoop/winget (follow-up changes).
- Using a git library instead of the git CLI.
