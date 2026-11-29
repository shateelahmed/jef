## REMOVED Requirements

### Requirement: Unix installation
**Reason**: jef ships as one binary per platform; copying scripts into `~/.jef` is obsolete.
**Migration**: Install from the GitHub Release (shell installer on macOS and Linux, PowerShell installer on Windows), or unpack the archive for your platform and put `jef` on PATH.

### Requirement: Unsupported platforms
**Reason**: Windows is supported by the release binary.
**Migration**: Use the Windows release archive or the PowerShell installer.

### Requirement: Command dispatch
**Reason**: There are no `jef-<command>` scripts; `jef` is the binary itself.
**Migration**: Run `jef <command>` directly.

### Requirement: Legacy scrippy install notice
**Reason**: The installer that printed the notice is removed.
**Migration**: Remove `~/.scrippy` and the old `export PATH=` line from your shell rc file by hand, or run `uninstall-scrippy.sh` from the bash branch once.

### Requirement: Scrippy uninstaller
**Reason**: `uninstall-scrippy.sh` is removed with the bash sources.
**Migration**: Perform the same manual steps: remove `~/.scrippy` and the old PATH line from your rc file.

### Requirement: Shell rc file selection
**Reason**: The bash installer is removed; PATH setup is done by the release installer or by hand.
**Migration**: Follow the installer's output, or add the install directory to PATH in your shell's rc file.

### Requirement: Configuration preservation
**Reason**: Configuration lives in config.toml, not in `~/.jef/.env`.
**Migration**: Run `jef config init` once to import an existing `~/.jef/.env`.

### Requirement: jef uninstaller
**Reason**: `uninstall.sh` is removed with the bash sources.
**Migration**: Delete the `jef` binary, remove the PATH line the installer added, and delete the config directory if the configuration is no longer wanted.

## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Release artifacts
A pushed tag matching `v*` SHALL trigger a GitHub Release built by the release workflow. The release SHALL contain one archive for each of the targets `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`, each holding the `jef` binary and with its own sha256 checksum; a shell installer for macOS and Linux; and a PowerShell installer for Windows.

#### Scenario: Tagged release
- **WHEN** a tag `v2.0.0` is pushed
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
- **THEN** the output is `jef 2.0.0` and the exit status is 0

### Requirement: Shell completions
`jef completions <shell>` SHALL print a completion script for bash, zsh, fish, powershell or elvish to stdout and exit 0 without touching any repository. Any other shell name SHALL be a usage error with exit status 2.

#### Scenario: Zsh completions
- **WHEN** the user runs `jef completions zsh`
- **THEN** a zsh completion script is printed and the exit status is 0

#### Scenario: Unsupported shell
- **WHEN** the user runs `jef completions tcsh`
- **THEN** a usage error naming the value is printed and the exit status is 2
