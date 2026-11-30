## Why

Windows users who prefer Scoop and Arch Linux users who use the AUR can't install jef with the tools they already use.

## What Changes

- **Scoop:** every stable release writes `bucket/jef.json` into the bucket `shateelahmed/scoop-bucket` (`scoop bucket add shateelahmed https://github.com/shateelahmed/scoop-bucket`, then `scoop install jef`). The manifest has `checkver` and `autoupdate`, suggests git, and installs `jef.exe` as a shim. `packaging/scoop/render.sh` writes it.
- **AUR:** every stable release updates the AUR package `jef-bin` (PKGBUILD and .SRCINFO) for x86_64 and aarch64, installing the release binary, the licence, docs and completions for bash, zsh and fish. `packaging/aur/render.sh` writes it.
- Both publish jobs skip release candidates, and do nothing but warn while their secret is missing, so a release never fails because a channel isn't set up yet.
- The Packaging workflow installs jef with Scoop from a rendered manifest and with pacman from a PKGBUILD built in an Arch Linux container, on every packaging change, without publishing.
- `packaging/setup.sh` also creates the Scoop bucket and its deploy key, and the AUR SSH key (its public half goes on the AUR account).

## Impact

- Specs: installation.
- Files: `packaging/{scoop,aur}/render.sh`, `.github/workflows/{publish-scoop,publish-aur,packaging,release}.yml`, `dist-workspace.toml`, `packaging/setup.sh`, README, CHANGELOG.
