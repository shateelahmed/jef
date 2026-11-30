#!/usr/bin/env bash
# One-time setup of the package channels. Run it once from the repository root:
#
#   bash packaging/setup.sh          # everything except the AUR
#   bash packaging/setup.sh --aur    # also the AUR key, once you have an AUR account
#
# It needs gh (logged in), gpg and ssh-keygen, and it:
#  1. creates the apt signing key in your gpg keyring (your keyring is the backup; it has no
#     passphrase because the release workflow signs unattended), writes its public part to
#     packaging/apt/jef.gpg and stores the private part as the APT_GPG_PRIVATE_KEY secret;
#  2. creates the public repository shateelahmed/homebrew-tap, adds a deploy key that can
#     write only to it, and stores that key as the HOMEBREW_TAP_DEPLOY_KEY secret;
#  3. creates the gh-pages branch (a placeholder page) and turns on GitHub Pages for it; the
#     release workflow adds the apt repository there;
#  4. creates the public repository shateelahmed/scoop-bucket with a deploy key, stored as the
#     SCOOP_BUCKET_DEPLOY_KEY secret;
#  5. with --aur only: creates the SSH key the release workflow pushes to the AUR with, stored
#     as the AUR_SSH_PRIVATE_KEY secret, and prints its public half for your AUR account. Do
#     this only once the account exists: with the secret set, releases push to the AUR, and a
#     push with a key the AUR doesn't know fails the release.
# Nothing is published: no release, tag or package. Each step is skipped when already done
# (the signing key secret is simply set again).
set -euo pipefail

repo=shateelahmed/jef
tap=shateelahmed/homebrew-tap
uid="jef apt repository <shateelahmed@users.noreply.github.com>"
cd "$(dirname "$0")/.."

echo "== apt signing key"
if ! gpg --batch --list-secret-keys "jef apt repository" >/dev/null 2>&1; then
    gpg --batch --passphrase '' --quick-gen-key "$uid" rsa4096 sign 5y
fi
key=$(gpg --batch --list-secret-keys --with-colons "jef apt repository" | awk -F: '/^fpr/ { print $10; exit }')
echo "key $key"
gpg --export "$key" > packaging/apt/jef.gpg
gpg --batch --armor --export-secret-keys "$key" | gh secret set APT_GPG_PRIVATE_KEY -R "$repo"

echo "== Homebrew tap"
if ! gh repo view "$tap" >/dev/null 2>&1; then
    work=$(mktemp -d)
    mkdir -p "$work/Formula"
    touch "$work/Formula/.gitkeep"
    cat > "$work/README.md" <<'EOF'
# shateelahmed/homebrew-tap

Homebrew formulae for [jef](https://github.com/shateelahmed/jef).

```sh
brew install shateelahmed/tap/jef
```

The formula is updated by jef's release workflow.
EOF
    gh repo create "$tap" --public --description "Homebrew formulae for jef"
    git -C "$work" init -q -b main
    git -C "$work" add -A
    git -C "$work" commit -q -m "chore: start the tap"
    git -C "$work" push -q "https://github.com/$tap.git" main
    rm -rf "$work"
fi
if ! gh secret list -R "$repo" | grep -q '^HOMEBREW_TAP_DEPLOY_KEY'; then
    keydir=$(mktemp -d)
    ssh-keygen -q -t ed25519 -N '' -C "jef release workflow" -f "$keydir/key"
    gh repo deploy-key add "$keydir/key.pub" -R "$tap" --allow-write --title "jef release workflow"
    gh secret set HOMEBREW_TAP_DEPLOY_KEY -R "$repo" < "$keydir/key"
    rm -rf "$keydir"
fi

echo "== GitHub Pages"
if ! git ls-remote --exit-code origin gh-pages >/dev/null 2>&1; then
    work=$(mktemp -d)
    git -C "$work" init -q -b gh-pages
    touch "$work/.nojekyll"
    printf '<!doctype html><meta charset="utf-8"><title>jef</title><p>Packages for <a href="https://github.com/shateelahmed/jef">jef</a>. The apt repository is in <a href="apt/">apt/</a>.</p>\n' > "$work/index.html"
    git -C "$work" add -A
    git -C "$work" commit -q -m "chore: start the package site"
    git -C "$work" push -q "https://github.com/$repo.git" gh-pages
    rm -rf "$work"
fi
if ! gh api "repos/$repo/pages" >/dev/null 2>&1; then
    gh api -X POST "repos/$repo/pages" -f "source[branch]=gh-pages" -f "source[path]=/" >/dev/null
fi
echo "site: $(gh api "repos/$repo/pages" --jq .html_url)"

echo "== Scoop bucket"
bucket=shateelahmed/scoop-bucket
if ! gh repo view "$bucket" >/dev/null 2>&1; then
    work=$(mktemp -d)
    mkdir -p "$work/bucket"
    touch "$work/bucket/.gitkeep"
    cat > "$work/README.md" <<'EOF'
# shateelahmed/scoop-bucket

[Scoop](https://scoop.sh) manifests for [jef](https://github.com/shateelahmed/jef).

```powershell
scoop bucket add shateelahmed https://github.com/shateelahmed/scoop-bucket
scoop install jef
```

The manifest is updated by jef's release workflow.
EOF
    gh repo create "$bucket" --public --description "Scoop manifests for jef"
    git -C "$work" init -q -b main
    git -C "$work" add -A
    git -C "$work" commit -q -m "chore: start the bucket"
    git -C "$work" push -q "https://github.com/$bucket.git" main
    rm -rf "$work"
fi
if ! gh secret list -R "$repo" | grep -q '^SCOOP_BUCKET_DEPLOY_KEY'; then
    keydir=$(mktemp -d)
    ssh-keygen -q -t ed25519 -N '' -C "jef release workflow" -f "$keydir/key"
    gh repo deploy-key add "$keydir/key.pub" -R "$bucket" --allow-write --title "jef release workflow"
    gh secret set SCOOP_BUCKET_DEPLOY_KEY -R "$repo" < "$keydir/key"
    rm -rf "$keydir"
fi

echo "== AUR"
if [ "${1:-}" != "--aur" ]; then
    echo "skipped (run with --aur once you have an AUR account)"
elif ! gh secret list -R "$repo" | grep -q '^AUR_SSH_PRIVATE_KEY'; then
    keydir=$(mktemp -d)
    ssh-keygen -q -t ed25519 -N '' -C "jef release workflow (AUR)" -f "$keydir/key"
    gh secret set AUR_SSH_PRIVATE_KEY -R "$repo" < "$keydir/key"
    echo
    echo "Add this public key to your AUR account (https://aur.archlinux.org -> My Account ->"
    echo "SSH Public Key), then save. It is shown only now; if you lose it, delete the"
    echo "AUR_SSH_PRIVATE_KEY secret and run this script again."
    echo
    cat "$keydir/key.pub"
    echo
    rm -rf "$keydir"
else
    echo "AUR_SSH_PRIVATE_KEY is already set."
fi

echo "== done. Commit packaging/apt/jef.gpg (the public key) if it changed."
