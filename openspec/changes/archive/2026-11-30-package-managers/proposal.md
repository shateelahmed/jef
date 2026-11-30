## Why

jef should install the way other command-line tools do: with Homebrew on macOS and Linux, apt on Debian and Ubuntu, and winget on Windows, including updates. The release installers and archives alone don't give that.

## What Changes

- **Homebrew:** every release updates the formula in the tap `shateelahmed/homebrew-tap` (`brew install shateelahmed/tap/jef`). The release workflow pushes to the tap with a deploy key that can write only there.
- **apt:** every release builds `.deb` packages (amd64 and arm64) from the release's Linux binaries and adds them to a signed apt repository served by GitHub Pages at `https://shateelahmed.github.io/jef/apt`. Releases go to the `stable` suite, release candidates to `unstable`. The packages depend on git and install shell completions for bash, zsh and fish.
- **winget:** `packaging/winget/render.sh` writes the manifests (`ShateelAhmed.jef`, a portable zip install) for a release, for submission to `microsoft/winget-pkgs`.
- Release candidates are published to the Homebrew tap and the apt `unstable` suite too, so a candidate can be tested end to end.
- A `Packaging` workflow checks the apt and winget packaging on every relevant change without publishing anything: it installs jef with apt from a throwaway signed repository and with winget from the rendered manifests.
- `packaging/setup.sh` does the one-time setup: the apt signing key, the tap repository and its deploy key, the repository secrets and GitHub Pages.

## Impact

- Specs: installation.
- Files: `Cargo.toml` (`homepage`, `[package.metadata.deb]`), `dist-workspace.toml`, `.github/workflows/{release,publish-apt,packaging}.yml`, `packaging/`, README, CHANGELOG.
