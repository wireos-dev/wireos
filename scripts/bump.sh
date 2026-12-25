#!/bin/sh
# Moves every pinned revision forward, in the checkouts next to this
# repository:
#
#   1. ../builtin-apps and ../demo-apps are made to use ViewWire at the
#      newest revision of its main branch on GitHub;
#   2. this repository is made to use that revision too, and its registry
#      to name the newest commit of each of those two.
#
# Each repository that changes is checked with its scripts/check.sh and
# then gets one commit. Nothing is pushed: the script ends by naming what
# to push, the apps first, since the registry names their commits.
#
#   scripts/bump.sh              ViewWire at the head of origin/main
#   scripts/bump.sh REVISION     ViewWire at that revision, which must be
#                                on GitHub
set -eu

cd "$(dirname "$0")/.."
root=$PWD
apps="builtin-apps demo-apps"
registry=crates/wireos-launcher/src/launcher/mod.rs

for name in viewwire $apps; do
    if [ ! -d "../$name/.git" ]; then
        echo "../$name is missing: check it out next to this repository" >&2
        exit 1
    fi
done
for dir in . $(printf '../%s ' $apps); do
    if [ -n "$(git -C "$dir" status --porcelain)" ]; then
        echo "$(cd "$dir" && pwd) has changes that are not committed" >&2
        exit 1
    fi
done

git -C ../viewwire fetch --quiet origin
revision=$(git -C ../viewwire rev-parse --verify --quiet "${1:-origin/main}^{commit}") || {
    echo "ViewWire has no revision ${1:-origin/main}" >&2
    exit 1
}
if ! git -C ../viewwire merge-base --is-ancestor "$revision" origin/main; then
    echo "ViewWire's $revision is not on GitHub's main branch: push it first" >&2
    exit 1
fi
short=$(git -C ../viewwire rev-parse --short "$revision")
echo "ViewWire at $short"

# One target directory for every repository, as in make-world.sh.
export CARGO_TARGET_DIR="$root/target"

# Makes the workspace in the current directory use ViewWire at $revision.
pin_viewwire() {
    sed -i "s|\(github.com/wireos-dev/viewwire\", rev = \"\)[0-9a-f]*\"|\1$revision\"|" Cargo.toml
    # Brings Cargo.lock up to date with Cargo.toml.
    cargo fetch --quiet
}

# Checks and commits what changed in the current directory, if anything.
commit() {
    if [ -z "$(git status --porcelain)" ]; then
        echo "==> $(basename "$PWD"): nothing to change"
        return
    fi
    echo "==> $(basename "$PWD"): checking"
    ./scripts/check.sh
    git commit --quiet --all --message "$1"
    echo "==> $(basename "$PWD"): committed $(git rev-parse --short HEAD)"
}

for name in $apps; do
    (cd "../$name" && pin_viewwire && commit "Use ViewWire at $short")
done

pin_viewwire
for name in $apps; do
    constant="$(echo "$name" | tr 'a-z-' 'A-Z_')_REVISION"
    grep -q "^const $constant: &str = \"[0-9a-f]*\";\$" "$registry" || {
        echo "$registry has no $constant" >&2
        exit 1
    }
    head=$(git -C "../$name" rev-parse HEAD)
    sed -i "s|^\(const $constant: &str = \"\)[0-9a-f]*\"|\1$head\"|" "$registry"
done
commit "Use ViewWire at $short and the newest apps"

# Names what is not on GitHub yet, in the order to push it.
for dir in $(printf '../%s ' $apps) .; do
    git -C "$dir" fetch --quiet origin
    if [ "$(git -C "$dir" rev-parse HEAD)" != "$(git -C "$dir" rev-parse origin/main)" ]; then
        echo "To push: git -C $(cd "$dir" && pwd) push origin main"
    fi
done
