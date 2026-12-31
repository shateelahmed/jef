# Changelog

All notable changes to jef are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

### Changed

- Commands that print a summary line now append how long the run took, for example `Summary: 4 done, 0 failed, 0 skipped in 1.2s` and `Summary: 3 deleted, 0 could not be deleted, 1 kept in 0.8s`. Waiting at a confirmation prompt is not counted. The time is rounded: tenths of a second under ten seconds, whole seconds under a minute, then `2m 05s` (or `1h 02m 03s`).
- **Breaking for scripts:** the summary line now ends with ` in <duration>`, so a script that matches the whole line exactly (for example `^Summary: 4 done, 0 failed, 0 skipped$`) no longer matches. Match the counts text as a prefix instead.

## 1.2.0 - 2026-12-31

### Added

- `jef pr <branch> [base]` (alias `jef mr`) opens a GitHub pull request (with `gh`) or a GitLab merge request (with `glab`) in every repository, after asking once for the title, description, reviewers, assignees (yourself by default), draft, labels and merge options. It checks first that the tools are installed and logged in, offers to push a branch that is only local, skips repositories that already have an open request, and `-n` prints the commands without changing anything. On GitHub, squash and branch deletion are set by turning on auto-merge.

## 1.1.4 - 2026-12-31

### Added

- `Cargo.toml` declares `rust-version = "1.88"`, so `cargo install jef` on an older toolchain fails with a clear message instead of a compile error, and CI checks that the crate still builds with `cargo build --locked` on Rust 1.88.0.

### Fixed

- The AUR package `jef-bin` depends on `libgcc` instead of `gcc-libs`, which Arch Linux has split into separate libraries. The Rust binary only needs `libgcc_s`, and building the package on a current Arch image failed with "Missing dependencies: gcc-libs".

## 1.1.3 - 2026-12-28

### Changed

- `jef merged -D` and its dry run end with a summary in branches, such as `Summary: 77 deleted, 2 could not be deleted, 3 kept` (it used to count repositories, so a run that deleted 77 branches could say `0 done` when every repository had one refused branch).

### Added

- The progress line counts the branches deleted while `jef merged -D` deletes (`23/77 branches deleted alpha`) and the tabs opened while `jef compare` opens them.

## 1.1.2 - 2026-12-22

### Fixed

- `cargo install jef --locked` no longer warns about yanked packages: `serde` is updated from the yanked 1.0.229 to 1.0.230.

## 1.1.1 - 2026-12-22

### Fixed

- `jef merged -D`: when origin refuses to delete one branch (for example a protected branch on GitLab), the other branches are still deleted; each refused branch shows the server's reason. In the plan, the dry run and the result, the counts include only branches that will be or were deleted.

## 1.1.0 - 2026-12-14

### Added

- `jef compare <branch> [base]` opens the git host's compare page (GitHub, GitLab or Bitbucket) for the branch in every repository whose origin has both branches; `-n` prints the URLs. A new `[forges]` config table names the kind of self-hosted servers, and `JEF_BROWSER` picks the program that opens URLs.
- An Agent Skill (`skills/jef/SKILL.md`) that teaches AI coding agents to use jef safely: read-only commands first, `--dry-run` before changes, and `--yes` only after the user approves.

## 1.0.0 - 2026-11-30

First release. jef is now a single binary for macOS, Linux and Windows, rewritten in Rust from the earlier bash scripts. The bash version stays available on the `bash` branch.

### Install

- Homebrew: `brew install shateelahmed/tap/jef`
- apt: add `https://shateelahmed.github.io/jef/apt` (see the README), then `sudo apt install jef`
- Scoop: `scoop bucket add shateelahmed https://github.com/shateelahmed/scoop-bucket`, then `scoop install jef`
- winget: `winget install ShateelAhmed.jef` (once Microsoft has reviewed the package, usually a few days after the release)
- macOS and Linux script: `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/shateelahmed/jef/releases/latest/download/jef-installer.sh | sh`
- Windows script: `powershell -ExecutionPolicy Bypass -c "irm https://github.com/shateelahmed/jef/releases/latest/download/jef-installer.ps1 | iex"`
- crates.io: `cargo install jef --locked`

### Commands

- Branches: `checkout`, `delete`, `find`, `merge` (with `--abort`), `merged`, `pull`, `push`, `rebase`, `sync` and `which`.
- Repositories: `fetch`, `status`, `stash` (`push`, `pop`, `clear`, `list`), `exec` and `migrate`.
- Setup: `config` (`path`, `show`, `edit`, `init`) and `completions` for bash, zsh, fish, PowerShell and elvish.

### Highlights

- `-d`, `-m` and `-j` work with every command. `-m` takes several repositories (`-m a,b`, `-m "a b"` or `-m a -m b`).
- Commands that only read or fetch run across repositories in parallel by default. Output is always printed in repository order, with stdout and stderr kept in the order they were written.
- A progress line on stderr (spinner, bar and the repositories being worked on) while commands run; `--no-progress` turns it off.
- Settings live in one TOML file: `~/.config/jef/config.toml` (`%APPDATA%\jef\config.toml` on Windows), or the path in `JEF_CONFIG`.
- Commands that change something offer `--dry-run`, and the ones that ask first accept `--yes`.
- Exit codes: 0 success, 1 configuration error or declined, 2 usage error or no terminal to ask on, 3 a repository failed.

### Moving from the bash version

- Run `jef config init` once. It turns `~/.jef/.env` into the new config file, including `MIGRATE_CMDS`, which becomes the `[migrate]` table.
- Then delete `~/.jef` and the line in your shell rc file that added `~/.jef/commands` to `PATH`.
- The stash flags are now subcommands: `jef stash pop`, `jef stash clear` and `jef stash list`.
- Errors go to stderr with an `error:` prefix, and an unknown command exits 2.
