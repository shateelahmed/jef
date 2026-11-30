## 1. Homebrew

- [x] 1.1 Add the homebrew installer, tap and publish job to `dist-workspace.toml`; regenerate `release.yml`
- [x] 1.2 Patch `release.yml`: push to the tap with a deploy key (`HOMEBREW_TAP_DEPLOY_KEY`)

## 2. apt

- [x] 2.1 `[package.metadata.deb]` in `Cargo.toml` (depends on git, completions, docs)
- [x] 2.2 `packaging/apt/build-debs.sh` and `packaging/apt/update-repo.sh`
- [x] 2.3 `.github/workflows/publish-apt.yml` as a cargo-dist publish job; patch its call in `release.yml` (path, contents permission)

## 3. winget

- [x] 3.1 `packaging/winget/render.sh`

## 4. Checks and setup

- [x] 4.1 `.github/workflows/packaging.yml`: apt install from a throwaway signed repository, winget validate and install
- [x] 4.2 `packaging/setup.sh` for the keys, secrets, tap repository and GitHub Pages
- [x] 4.3 README and CHANGELOG install instructions
