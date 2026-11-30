#!/usr/bin/env bash
# Build jef .deb packages from the Linux release archives.
#
#   packaging/apt/build-debs.sh <dir with jef-<triple>.tar.xz archives>
#
# Writes target/debian/jef_<version>_<arch>.deb for every archive found. Needs cargo-deb.
# The shell completions are generated with the x86_64 binary when present (they are the same
# for every architecture), else with the first binary that runs here.
set -euo pipefail

archives=${1:?usage: build-debs.sh <archive dir>}
cd "$(dirname "$0")/../.."

shopt -s nullglob
found=("$archives"/jef-*-unknown-linux-gnu.tar.xz)
if [ ${#found[@]} -eq 0 ]; then
    echo "no jef-*-unknown-linux-gnu.tar.xz in $archives" >&2
    exit 1
fi

triples=()
for archive in "${found[@]}"; do
    name=$(basename "$archive" .tar.xz)
    triple=${name#jef-}
    work=$(mktemp -d)
    tar -xJf "$archive" -C "$work"
    binary=$(find "$work" -type f -name jef | head -n 1)
    [ -n "$binary" ] || { echo "no jef binary in $archive" >&2; exit 1; }
    mkdir -p "target/$triple/release"
    install -m 755 "$binary" "target/$triple/release/jef"
    rm -rf "$work"
    triples+=("$triple")
done

mkdir -p target/completions
generator=""
for triple in x86_64-unknown-linux-gnu "${triples[@]}"; do
    candidate="target/$triple/release/jef"
    if [ -x "$candidate" ] && "$candidate" --version >/dev/null 2>&1; then
        generator=$candidate
        break
    fi
done
[ -n "$generator" ] || { echo "none of the binaries runs on this machine" >&2; exit 1; }
"$generator" completions bash > target/completions/jef.bash
"$generator" completions zsh > target/completions/_jef
"$generator" completions fish > target/completions/jef.fish

for triple in "${triples[@]}"; do
    cargo deb --no-build --no-strip --target "$triple" --output target/debian/
done
ls -l target/debian/
