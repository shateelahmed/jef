## ADDED Requirements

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
