#!/bin/sh
# Puts this checkout and every checkout under world/ at a release, so
# that scripts/make-world.sh, run next, builds exactly that release,
# whatever scripts/bump-world.sh has moved world.lock to on main since.
# scripts/make-world.sh --release VERSION runs it and then builds.
#
#   scripts/checkout-release.sh 0.9.0
#
# The tag v0.9.0 of this repository is a commit whose world.lock names
# the commits tagged v0.9.0 in the others (scripts/release-world.sh).
# Each tag is checked against that lock before anything changes, and
# every checkout is left detached at its commit. A checkout with changes
# that are not committed stops the script, and is never reset; so does
# one at commits that no branch or tag holds, which leaving would lose.
# Files git does not track stay.
#
# The checkout of this repository changes this very file, and a shell
# reads a script as it runs it: everything is in main, which the shell
# has read whole before it runs the line that calls it, and that line
# also exits, so nothing more is read from the file.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

fail() {
    echo "$1" >&2
    exit 1
}

# Stops unless the checkout in directory $1 may be put at commit $2:
# it has no changes that are not committed, and a branch or a tag holds
# the commit it is at, so that nothing is lost by leaving it.
may_move() {
    name=$(basename "$1")
    head=$(git -C "$1" rev-parse HEAD)
    [ "$head" = "$2" ] && return 0
    if is_dirty "$1"; then
        fail "$name has changes that are not committed: commit or stash them first"
    fi
    if [ -z "$(git -C "$1" for-each-ref --count=1 --contains "$head" refs/heads refs/remotes refs/tags)" ]; then
        fail "$name is at $(git -C "$1" rev-parse --short HEAD), which no branch or tag holds: make a branch of it first"
    fi
}

# Prints the commit that tag $2 of the checkout in directory $1 is on,
# or nothing if there is no such tag.
tagged() {
    git -C "$1" rev-parse --quiet --verify "refs/tags/$2^{commit}" || true
}

main() {
    if [ $# != 1 ]; then
        echo "usage: scripts/checkout-release.sh VERSION" >&2
        exit 2
    fi
    version=$1
    if ! echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
        echo "$version is not a version such as 0.9.0" >&2
        exit 2
    fi
    tag=v$version

    git fetch --quiet --tags origin
    release=$(tagged "$root" "$tag")
    [ -n "$release" ] || fail "wireos has no tag $tag"
    # The lock of the release, which may differ from the one here.
    lock=$(git show "$release:world.lock" | grep -v '^#' | grep .)

    # Every check before any checkout changes.
    echo "$lock" | while read -r repository revision; do
        dir=$(checkout_of "$repository")
        name=$(basename "$dir")
        if [ ! -e "$dir/.git" ]; then
            echo "==> cloning $repository"
            mkdir -p "$(dirname "$dir")"
            git clone --quiet "$repository" "$dir"
        fi
        git -C "$dir" fetch --quiet --tags origin
        commit=$(tagged "$dir" "$tag")
        [ -n "$commit" ] || fail "$name has no tag $tag"
        [ "$commit" = "$revision" ] ||
            fail "$name's tag $tag is $(git -C "$dir" rev-parse --short "$commit"), but the world.lock of wireos's $tag names $(git -C "$dir" rev-parse --short "$revision")"
        may_move "$dir" "$revision"
    done
    may_move "$root" "$release"

    echo "$lock" | while read -r repository revision; do
        dir=$(checkout_of "$repository")
        if [ "$(git -C "$dir" rev-parse HEAD)" != "$revision" ]; then
            git -C "$dir" checkout --quiet --detach "$revision"
        fi
        echo "$(basename "$dir"): $tag, $(git -C "$dir" rev-parse --short HEAD)"
    done
    if [ "$(git rev-parse HEAD)" != "$release" ]; then
        git checkout --quiet --detach "$release"
    fi
    echo "wireos: $tag, $(git rev-parse --short HEAD)"
}

main "$@"; exit
