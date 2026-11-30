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

### Requirement: Homebrew tap
Every published release SHALL update the `jef` formula in the tap repository `shateelahmed/homebrew-tap`, so `brew install shateelahmed/tap/jef` installs that release and `brew upgrade` moves to it. The release workflow SHALL push to the tap with a deploy key that can write only to that repository.

#### Scenario: Install with Homebrew
- **WHEN** a user runs `brew install shateelahmed/tap/jef` after a release
- **THEN** jef of that release is installed and `jef --version` prints its version

### Requirement: apt repository
Every published release SHALL build `.deb` packages for amd64 and arm64 from the release's Linux binaries and add them to a signed apt repository served at `https://shateelahmed.github.io/jef/apt`, with the public key at `apt/jef.gpg`. Releases SHALL go to the `stable` suite and release candidates to `unstable`. The package SHALL depend on `git` and install the bash, zsh and fish completions.

#### Scenario: Install with apt
- **WHEN** a user adds the repository with its key and runs `sudo apt install jef`
- **THEN** jef is installed in `/usr/bin`, its completions are installed and `jef --version` prints the release version

#### Scenario: Packaging check
- **WHEN** a change to the packaging is pushed
- **THEN** the Packaging workflow builds the package, installs it with apt from a throwaway signed repository and runs `jef --version`, without publishing anything

### Requirement: winget manifests
`packaging/winget/render.sh <version> <zip> <url> <dir>` SHALL write the version, installer and default-locale manifests of `ShateelAhmed.jef` for that release: a portable install of `jef.exe` from the Windows zip, with its SHA-256, the `jef` command alias and a dependency on `Git.Git`.

#### Scenario: Packaging check on Windows
- **WHEN** a change to the packaging is pushed
- **THEN** the Packaging workflow renders the manifests for a locally built zip, `winget validate` accepts them and `winget install --manifest` installs a working `jef`

### Requirement: Scoop bucket
Every stable release SHALL write `bucket/jef.json` into the Scoop bucket `shateelahmed/scoop-bucket`, so `scoop install jef` (after `scoop bucket add shateelahmed https://github.com/shateelahmed/scoop-bucket`) installs that release. The manifest SHALL point at the release's Windows zip with its SHA-256, expose `jef.exe` as `jef`, suggest git, and carry `checkver` and `autoupdate` for later releases. Release candidates SHALL NOT be written to the bucket.

#### Scenario: Install with Scoop
- **WHEN** a user adds the bucket and runs `scoop install jef` after a release
- **THEN** jef of that release is installed and `jef --version` prints its version

#### Scenario: Scoop packaging check
- **WHEN** a change to the packaging is pushed
- **THEN** the Packaging workflow renders the manifest for a locally built zip and `scoop install` installs a working `jef` from it, without publishing anything

### Requirement: AUR package
Every stable release SHALL update the AUR package `jef-bin` with a PKGBUILD and a matching .SRCINFO for x86_64 and aarch64 that install the release binary to `/usr/bin/jef`, the licence, the docs and completions for bash, zsh and fish, and depend on git. Release candidates SHALL NOT be published to the AUR.

#### Scenario: Install from the AUR
- **WHEN** a user runs `yay -S jef-bin` after a release
- **THEN** jef of that release is installed with its completions and `jef --version` prints its version

#### Scenario: AUR packaging check
- **WHEN** a change to the packaging is pushed
- **THEN** the Packaging workflow builds the package with makepkg in an Arch Linux container, checks that the .SRCINFO matches the PKGBUILD, installs it with pacman and runs `jef --version`

### Requirement: Channels that are not set up yet
A publish job whose credentials are missing SHALL warn and do nothing instead of failing, so the release and the other channels still complete.

#### Scenario: Missing AUR key
- **WHEN** a release runs before the AUR_SSH_PRIVATE_KEY secret exists
- **THEN** the AUR job logs a warning, succeeds, and the release is announced
