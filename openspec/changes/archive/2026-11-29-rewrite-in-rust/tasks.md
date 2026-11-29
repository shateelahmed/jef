## 1. Setup
- [x] 1.1 Branch `bash` keeps the bash app; work happens on branch `rust`
- [x] 1.2 Delta specs for the changed behaviour (config, CLI, stash, which, installation, removed bash-only requirements)

## 2. Core
- [x] 2.1 Cargo project, cli.rs, main.rs exit-code mapping, config.rs (+ config subcommand and .env import), repos.rs, git.rs, parallel.rs, ui/*
- [x] 2.2 Test fixture (tests/common) and unit tests for the core

## 3. Commands
- [x] 3.1 which, fetch, find, pull, push, exec, status
- [x] 3.2 merge (incl. --abort), rebase, delete, checkout (incl. picker), migrate, stash
- [x] 3.3 merged, sync

## 4. Release and docs
- [x] 4.1 cargo-dist release workflow and installers; CI workflow (fmt, clippy, test on macOS, Linux, Windows); completions
- [x] 4.2 README rewrite, AGENTS.md checks, remove the bash sources, tests and install scripts
