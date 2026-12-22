#!/usr/bin/env bash
# Fail when Cargo.lock pins a crates.io version that has been yanked.
#
#   packaging/check-yanked.sh [Cargo.lock]
#
# `cargo install jef --locked` warns about every yanked package in the published lock file,
# and a published lock file can't be changed, so run this before every release. Fix a hit
# with `cargo update -p <name>`.
set -euo pipefail

lock=${1:-Cargo.lock}
python3 - "$lock" <<'PY'
import json, re, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor

# [[package]] blocks of name/version/source lines (no tomllib: it needs Python 3.11)
packages = []
for block in open(sys.argv[1]).read().split("[[package]]")[1:]:
    fields = dict(re.findall(r'^(name|version|source) = "([^"]*)"', block, re.M))
    if fields.get("source", "").startswith("registry+"):
        packages.append((fields["name"], fields["version"]))

def yanked(pkg):
    name, version = pkg
    req = urllib.request.Request(
        f"https://crates.io/api/v1/crates/{name}/{version}",
        headers={"User-Agent": "jef-release-check"},
    )
    with urllib.request.urlopen(req, timeout=30) as r:
        return pkg, json.load(r)["version"]["yanked"]

with ThreadPoolExecutor(8) as pool:
    hits = [pkg for pkg, y in pool.map(yanked, packages) if y]
for name, version in hits:
    print(f"yanked: {name} {version} (cargo update -p {name})")
print(f"checked {len(packages)} packages, {len(hits)} yanked")
sys.exit(1 if hits else 0)
PY
