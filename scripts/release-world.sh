#!/bin/sh
# Releases the whole system as one version: every repository gets that
# version and the tag vVERSION, on the commits that world.lock names and
# on the commit of this repository that holds that lock. So the same tag
# in all four repositories is a system that was built and checked
# together.
#
#   scripts/release-world.sh 0.3.0
#   scripts/release-world.sh 0.3.0 --yes   # does not ask before pushing
#
# It sets the version in every repository under world/ and commits it,
# checks and builds all repositories, and then, after asking, pushes them, moves
# world.lock to those commits, sets the version here, tags all four, and
# pushes this repository and the tags.
#
# Every repository must be on its main branch with nothing to commit and
# nothing to push or to pull, and one that has a CHANGELOG.md must
# describe the version there already. A release that stopped half way
# can be run again with the same version.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

usage() {
    echo "usage: scripts/release-world.sh VERSION [--yes]" >&2
    exit 2
}

[ $# -ge 1 ] || usage
version=$1
yes=
case "${2:-}" in
    "") ;;
    --yes) yes=1 ;;
    *) usage ;;
esac
if ! echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "$version is not a version such as 0.3.0" >&2
    exit 2
fi
tag=v$version

clone_missing
# The directory of every repository, this one last.
dirs=$(
    locked | while read -r repository revision; do
        checkout_of "$repository"
    done
    echo "$root"
)

fail() {
    echo "$1" >&2
    exit 1
}

# Whether every commit of directory $1 that is not on GitHub is one that
# an earlier run of this release made.
only_this_release() {
    git -C "$1" log --format=%s origin/main..HEAD |
        grep -v -x -e "Release $version" | grep -v -q '^Move to the newest ' && return 1
    return 0
}

# Stops unless the repository in directory $1 can be released.
ready() {
    name=$(basename "$1")
    [ -x "$1/scripts/set-version.sh" ] || fail "$name has no scripts/set-version.sh"
    [ "$(git -C "$1" symbolic-ref --quiet --short HEAD || true)" = main ] ||
        fail "$name is not on its main branch"
    is_dirty "$1" && fail "$name has changes that are not committed"
    git -C "$1" fetch --quiet --tags origin
    [ "$(git -C "$1" rev-list --count HEAD..origin/main)" = 0 ] ||
        fail "$name is behind GitHub"
    only_this_release "$1" || fail "$name has commits that are not pushed"
    if git -C "$1" rev-parse --quiet --verify "refs/tags/$tag" >/dev/null; then
        fail "$name has the tag $tag already"
    fi
    if [ -e "$1/CHANGELOG.md" ] && ! grep -q "^## \[$version\]" "$1/CHANGELOG.md"; then
        fail "$name's CHANGELOG.md does not describe $version"
    fi
    return 0
}

# Sets the version of the repository in directory $1 and commits it, if
# that changes anything.
set_version() {
    "$1/scripts/set-version.sh" "$version"
    if is_dirty "$1"; then
        git -C "$1" commit --quiet --all --message "Release $version"
        echo "$(basename "$1"): $(git -C "$1" log --oneline -1)"
    fi
}

for dir in $dirs; do
    ready "$dir"
done

echo "==> setting the version of the repositories under world/"
for dir in $dirs; do
    [ "$dir" = "$root" ] || set_version "$dir"
done
./scripts/check-world.sh
# Building says what checking does not: whether every program was built
# with the ViewWire in world/viewwire.
./scripts/make-world.sh --local

if [ -z "$yes" ]; then
    confirm "Push all four repositories and tag them $tag?" || exit 1
fi

for dir in $dirs; do
    [ "$dir" = "$root" ] || git -C "$dir" push --quiet origin main
done
# The lock follows what was just pushed, and is checked and committed.
./scripts/bump-world.sh
# The lock took the newest commits on GitHub, which are the ones here
# unless somebody pushed meanwhile. A tag must be on what the lock names.
locked > "$root/out/release-lock"
while read -r repository revision; do
    dir=$(checkout_of "$repository")
    [ "$(git -C "$dir" rev-parse HEAD)" = "$revision" ] ||
        fail "world.lock does not name the commit $(basename "$dir") is at"
done < "$root/out/release-lock"
rm "$root/out/release-lock"
set_version "$root"

for dir in $dirs; do
    git -C "$dir" tag --annotate "$tag" --message "WireOS $version"
done
git push --quiet origin main
for dir in $dirs; do
    git -C "$dir" push --quiet origin "$tag"
    echo "$(basename "$dir"): $tag is $(git -C "$dir" rev-parse --short "$tag^{commit}")"
done
echo "Released $version."
