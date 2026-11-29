# installation Specification

## Purpose
Building and releasing the single `jef` binary for macOS, Linux and Windows, installing it (release installers or `cargo install`), and its command-line surface: help, version and shell completions.

## Requirements

### Requirement: Dispatcher help and unknown commands
The `jef` binary, parsed by clap, SHALL list every command with a one-line description for `jef help`, `jef -h` and `jef --help`, and exit 0. `jef help <command>` and `jef <command> --help` SHALL show that command's usage and exit 0. Run with no command it SHALL print the usage to stderr and exit 2. An unknown subcommand SHALL print clap's "unrecognized subcommand" error and exit 2.

#### Scenario: Help listing
- **WHEN** the user runs `jef help`
- **THEN** every command and its description is listed and the exit status is 0

#### Scenario: No command
- **WHEN** the user runs `jef` with no arguments
- **THEN** the usage is printed to stderr and the exit status is 2

#### Scenario: Help for one command
- **WHEN** the user runs `jef help delete`
- **THEN** the output is the same as `jef delete --help` and the exit status is 0

#### Scenario: Unknown command
- **WHEN** the user runs `jef nonsense`
- **THEN** clap reports "unrecognized subcommand 'nonsense'" with the usage and the exit status is 2

### Requirement: Release artifacts
A pushed tag matching `v*` SHALL trigger a GitHub Release built by the release workflow. The release SHALL contain one archive for each of the targets `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`, each holding the `jef` binary and with its own sha256 checksum; a shell installer for macOS and Linux; and a PowerShell installer for Windows.

#### Scenario: Tagged release
- **WHEN** a tag `v1.0.0` is pushed
- **THEN** a GitHub Release is published with the five archives, their sha256 checksums and both installers

#### Scenario: Untagged push
- **WHEN** a branch is pushed without a `v*` tag
- **THEN** no GitHub Release is published

#### Scenario: Shell installer
- **WHEN** the user runs the shell installer on macOS with an aarch64 CPU
- **THEN** the aarch64 macOS binary is installed in a directory on PATH and `jef --version` prints the released version

### Requirement: Version output
`jef --version` and `jef -V` SHALL print `jef <version>`, the package version, to stdout and exit 0 without touching any repository.

#### Scenario: Version
- **WHEN** the user runs `jef --version`
- **THEN** the output is `jef 1.0.0` and the exit status is 0

### Requirement: Shell completions
`jef completions <shell>` SHALL print a completion script for bash, zsh, fish, powershell or elvish to stdout and exit 0 without touching any repository. Any other shell name SHALL be a usage error with exit status 2.

#### Scenario: Zsh completions
- **WHEN** the user runs `jef completions zsh`
- **THEN** a zsh completion script is printed and the exit status is 0

#### Scenario: Unsupported shell
- **WHEN** the user runs `jef completions tcsh`
- **THEN** a usage error naming the value is printed and the exit status is 2
