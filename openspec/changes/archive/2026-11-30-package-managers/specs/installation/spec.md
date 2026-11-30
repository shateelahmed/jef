## ADDED Requirements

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
