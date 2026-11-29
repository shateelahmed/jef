# Design: jef in Rust

This document is the contract for the implementation. Where it is silent, today's behaviour (openspec/specs/*, the bash sources on branch `bash`) applies, with output adapted to the shared helpers below.

## Crate
- One binary crate `jef` at the repository root (`Cargo.toml`, `src/`, `tests/`), edition 2021, MSRV = current stable. Version 2.0.0.
- Dependencies: clap (derive, wrap_help), clap_complete, serde (derive), toml, dirs, anyhow, thiserror, anstream + anstyle (or owo-colors), crossterm, globset, shell-words (only if needed for display). Dev: assert_cmd, predicates, tempfile.
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must pass on macOS, Linux and Windows.

## Modules
| Module | Responsibility | Ported from |
|---|---|---|
| `main.rs` | parse, load config, dispatch, map errors to exit codes | commands/jef.sh |
| `cli.rs` | clap derive: `Cli { global: GlobalArgs, command: Command }` | lib/cli.sh |
| `config.rs` | TOML config, location, `config` subcommand, .env import | lib/load-env.sh, env-list.sh |
| `repos.rs` | target dir resolution, discovery, skip, `-m` filter | lib/target-directory.sh, repos.sh, skip-directory.sh, verify-git-repo.sh |
| `git.rs` | `Git::new(dir)`: `run`, `output`, `ok`, `ref_exists`, `current_branch`, `ahead_behind`, `merge_in_progress`, `rebase_in_progress`, `stash_count` | scattered git calls |
| `parallel.rs` | run a closure per repo with N workers (std::thread::scope), each producing an `Outcome` + captured output; print in repo order; `-j 1` streams | lib/repos.sh parallel_run |
| `ui/color.rs` | styles; colour only when stdout is a terminal, `NO_COLOR` unset/empty and `--no-color` not given | terminal-color-codes.sh |
| `ui/confirm.rs` | `confirm(question, verb, past) -> Result` | lib/confirm.sh |
| `ui/picker.rs` | checkbox picker with disabled rows (crossterm raw mode on the terminal), key handling separated from I/O so it is unit-testable | lib/select.sh |
| `ui/table.rs` | aligned columns, widths from plain text, colour applied after padding | status table |
| `ui/tree.rs` | bulleted repo → group → item lists with counts | merged / sync / stash list |
| `ui/report.rs` | repo header "Working directory <name>", banner lines, `Summary` | print_repo_header, finish_run |
| `commands/<name>.rs` | one per command | commands/jef-<name>.sh |

## Exit codes (unchanged)
0 success; 1 target/config problem, missing required config (DEFAULT_BRANCH for sync, migrate table for migrate) or declined at a prompt; 2 usage error (clap errors must exit 2, not clap's default for --help which stays 0), unknown -m name, invalid branch name, branch absent everywhere, no terminal without --yes; 3 at least one repository failed. An unknown subcommand is a clap usage error (exit 2; the old 127 goes away).

## CLI surface
Global (before or after the subcommand, clap `global = true`):
- `-d, --directory DIR` target directory (overrides config and `JEF_TARGET_DIR`)
- `-m, --repo REPOS` repeatable; each value split on commas and whitespace; names accumulate
- `-j, --jobs N` positive integer; default per command (see below)
- `--no-color`
- `-h/--help`, `-V/--version`

Subcommands (positionals and own flags; behaviour as in the current specs):
- `checkout <branch>` | `checkout -b/--new <new_branch> <base>` (picker unless -m; no terminal and no -m → exit 2)
- `delete <branch> [-r/--remote] [-n] [-y]` (`--delete-remote-branch` kept as an alias)
- `exec [-n] [-b/--branch B] [--] <command>...` (trailing_var_arg: everything from the first non-option word is the command)
- `fetch` (default -j = CPUs)
- `find <branch>` (default -j = CPUs)
- `merge <source> <target> [-n]` | `merge --abort [-n]`
- `merged [-l] [-r] [-D] [-n] [-y] [--include-empty]` (default -j = CPUs for the scan)
- `migrate [-n] [-b/--branch B]`
- `pull <branch>`
- `push <branch> [-n]`
- `rebase <branch> <onto> [-p/--push] [-n] [-y]`
- `stash [push] [-u] [-n]`, `stash pop [-n]`, `stash clear [-n] [-y]`, `stash list`
- `status [-f/--fetch]` (default -j = CPUs)
- `sync [-r/--rebase] [-n] [-y]` (default -j = CPUs)
- `which`
- `config path | show | edit | init [--force]`
- `completions <bash|zsh|fish|powershell|elvish>`

Default -j: CPUs (`std::thread::available_parallelism`) for fetch, find, status, merged, sync; 1 for all others.

## Configuration
Location: `$XDG_CONFIG_HOME/jef/config.toml` if XDG_CONFIG_HOME is set, else `~/.config/jef/config.toml` on macOS and Linux, `%APPDATA%\jef\config.toml` on Windows. `JEF_CONFIG` overrides the path (used by tests).
```toml
target_dir = "~/code"            # ~ expanded; JEF_TARGET_DIR and -d override
default_branch = "main"
protected_branches = ["dev", "qa", "release/*"]
skip_dirs = ["archived"]

[migrate]
order-service = "docker exec order-app php artisan migrate --force"
```
- Unknown keys are an error naming the key (exit 1). A missing file is fine (empty config).
- `config path` prints the path; `show` prints the effective config; `edit` opens `$VISUAL`/`$EDITOR` (fallback `vi`, `notepad` on Windows), creating the file from a commented template; `init` writes the template, or imports `~/.jef/.env` when it exists (parsed as data exactly like lib/load-env.sh: KEY=VALUE, trimming, one pair of quotes, leading ~/$HOME/${HOME} expansion; comma lists → arrays; MIGRATE_CMDS split on ';' outside quotes and on the first ':' → [migrate] table). `init` refuses to overwrite an existing file without `--force`.

## Repositories
First-level directories of the target directory that contain a `.git` entry (dir or file), sorted by name (byte order), minus `skip_dirs` (exact names). `-m` names must be among those; the first unknown one → "unknown repository '<name>' (not a git repository in the target directory, or listed in skip_dirs)", exit 2, before any output. With `-m` only the named repositories exist for the command.

## Running git and commands
- git is always run as `Command::new("git").arg("-C").arg(dir)...` with argv; never through a shell. Branch names starting with `-` are rejected (exit 2).
- exec/migrate: one argument → `sh -c <arg>` (Unix) / `cmd /C <arg>` (Windows); several → argv. cwd = repo, `JEF_REPO` = repo directory name, stdin null.

## Output
- Banner lines as today ("Target directory: …", "Repositories: all|<names>", command-specific lines), coloured values.
- Per repo "Working directory <name>" header (bold) for commands that print per repo.
- Summary line "Summary: X done, Y failed, Z skipped" for the commands that have it today.
- Parallel runs buffer each repo's output and print in repo order; a progress line "N/M repositories" on stderr when stderr is a terminal, cleared at the end.
- `which` prints a borderless table "Repository  Branch" like `status`.

## Decisions from the spec review
- Release targets: aarch64-apple-darwin, x86_64-apple-darwin, x86_64-unknown-linux-gnu, aarch64-unknown-linux-gnu, x86_64-pc-windows-msvc; archives with a sha256 checksum each, plus shell and PowerShell installers (cargo-dist defaults).
- `jef` with no subcommand prints the usage to stderr and exits 2.
- Missing `default_branch` (sync, merged, delete when it needs it): "default_branch is not set in <config path>", exit 1. Missing `[migrate]` table: "no [migrate] table in <config path>", exit 1.
- `config show` prints the effective configuration as TOML.
- `skip_dirs` and `protected_branches` are arrays: the bash whitespace errors (Invalid SKIP_DIRS / Invalid PROTECTED_BRANCHES) are gone; a value of the wrong type is a config error naming the key (exit 1); entries are used as given.
- Timing is never asserted in tests; parallel runs are checked by ordered output.

## Testing
- `tests/common/mod.rs`: fixture builder (temp dir; for each repo a bare origin + clone with one commit on `main`; helpers add_local_branch, remote_only_branch, commit_on, remote_commit, checkout, write_config) and `jef(args)` returning an assert_cmd `Command` with `JEF_CONFIG` pointing at the fixture's config, `NO_COLOR=1`, `GIT_*` author env set, HOME isolated.
- One integration file per command, porting the scenarios of tests/<cmd>.bats (on branch bash) and of the specs.
- Prompts: tests feed stdin; "no terminal" is the default in tests. The picker's key handling is unit-tested.
