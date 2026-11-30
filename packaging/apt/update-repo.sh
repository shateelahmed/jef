#!/usr/bin/env bash
# Add .deb packages to the signed apt repository kept on the gh-pages branch.
#
#   packaging/apt/update-repo.sh <repo dir> <suite> <gpg key id> <deb>...
#
# <repo dir> is the apt directory of the site (e.g. site/apt). <suite> is "stable" for releases
# and "unstable" for release candidates. Needs reprepro and the signing key in gpg's keyring.
set -euo pipefail

repo=${1:?usage: update-repo.sh <repo dir> <suite> <key id> <deb>...}
suite=${2:?suite}
key=${3:?key id}
shift 3
[ $# -gt 0 ] || { echo "no .deb files given" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)

mkdir -p "$repo/conf"
: > "$repo/conf/distributions"
for name in stable unstable; do
    cat >> "$repo/conf/distributions" <<EOF
Origin: jef
Label: jef
Suite: $name
Codename: $name
Architectures: amd64 arm64
Components: main
Description: jef, git across every repository of a directory
SignWith: $key

EOF
done
echo verbose > "$repo/conf/options"

for deb in "$@"; do
    reprepro -b "$repo" includedeb "$suite" "$deb"
done
install -m 644 "$here/jef.gpg" "$repo/jef.gpg"
