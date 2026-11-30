#!/usr/bin/env bash
# Build the demo workspace that docs/demo/demo.tape records: four repositories of a made-up
# project "amazing", each cloned from a local bare origin, in /tmp/jef-demo. Source it, so it
# can set the environment of the recording shell:
#
#   source docs/demo/setup.sh
#
# Nothing outside /tmp/jef-demo is touched: git and jef use their own config files there.

demo=/tmp/jef-demo
rm -rf "$demo"
mkdir -p "$demo/origins" "$demo/amazing"

export GIT_CONFIG_GLOBAL="$demo/gitconfig"
export GIT_CONFIG_NOSYSTEM=1
export JEF_CONFIG="$demo/config.toml"
cat > "$GIT_CONFIG_GLOBAL" <<'EOF'
[user]
	name = Demo
	email = demo@example.invalid
[init]
	defaultBranch = main
[advice]
	detachedHead = false
EOF
cat > "$JEF_CONFIG" <<EOF
target_dir = "$demo/amazing"
default_branch = "main"
EOF

(
    set -e
    cd "$demo"
    for repo in api billing web worker; do
        git init -q --bare "origins/$repo.git"
        git clone -q "origins/$repo.git" "amazing/$repo" 2>/dev/null
        cd "amazing/$repo"
        echo "$repo" > README.md
        git add README.md
        git commit -qm "initial"
        git push -q -u origin main
        cd "$demo"
    done
    cd amazing
    # feature "awesome" lives in api and web; web has a change in progress
    (cd api && git checkout -qb awesome && echo a > a && git add a && git commit -qm "awesome" && git push -qu origin awesome && git checkout -q main)
    (cd web && git checkout -qb awesome && echo a > a && git add a && git commit -qm "awesome" && git push -qu origin awesome && git checkout -q main && echo "draft" >> README.md)
    # billing has a fix that was merged weeks ago and never cleaned up
    (cd billing && git checkout -qb fix-login && echo f > f && git add f && git commit -qm "fix login" && git push -qu origin fix-login \
        && git checkout -q main && git merge -q --no-ff -m "Merge fix-login" fix-login && git push -q origin main)
    # worker is on a local-only branch with a stash
    (cd worker && echo w > w.txt && git add w.txt && git stash -q && git checkout -qb cool)
)

cd "$demo"
export PS1='$ '
clear
