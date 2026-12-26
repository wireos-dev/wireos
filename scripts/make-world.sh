#!/bin/sh
# Builds the whole system from source into out/: the server, the launcher
# service, the home apps, every app in the launcher service's registry,
# and ViewWire's web display.
#
# The other repositories are checked out under world/, and are cloned
# there if they are missing. They are ordinary checkouts, to work in. Each
# is built with its own scripts/build.sh, which this script does not look
# into. All of the system is built with world/viewwire, whatever revision
# of ViewWire a repository asks for.
#
#   scripts/make-world.sh           build what world.lock names: every
#                                   checkout must be at the commit the
#                                   lock names, with no changes that are
#                                   not committed, or the script stops. A
#                                   checkout that is only behind is
#                                   fast-forwarded.
#   scripts/make-world.sh --local   build the checkouts as they are, with
#                                   their changes
#   scripts/make-world.sh --force   put every checkout at the commit the
#                                   lock names, dropping changes that are
#                                   not committed, after asking; then
#                                   build
#
# Then run it with:
#
#   out/bin/wireos-server --web-dir out/web
#
# Building the web display needs the wasm32-unknown-unknown target and a
# matching wasm-bindgen CLI; see ViewWire's README.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh
. scripts/tools.sh

mode=locked
case "${1:-}" in
    "") ;;
    --local) mode=local ;;
    --force) mode=forced ;;
    *) echo "usage: $0 [--local | --force]" >&2; exit 2 ;;
esac

# Prints what keeps the checkout of repository $1 from being built as
# revision $2, or nothing. Fast-forwards a checkout that is only behind.
problem_of() {
    dir=$(checkout_of "$1")
    name=$(basename "$dir")
    if ! git -C "$dir" cat-file -e "$2^{commit}" 2>/dev/null; then
        git -C "$dir" fetch --quiet origin
    fi
    if ! git -C "$dir" cat-file -e "$2^{commit}" 2>/dev/null; then
        echo "world.lock names commit $2 of $name, which $1 does not have" >&2
        exit 1
    fi
    head=$(git -C "$dir" rev-parse HEAD)
    short=$(git -C "$dir" rev-parse --short "$2")
    if is_dirty "$dir"; then
        count=$(git -C "$dir" status --porcelain --untracked-files=no | wc -l | tr -d ' ')
        echo "$name: $count file(s) with changes that are not committed"
    elif [ "$head" = "$2" ]; then
        :
    elif git -C "$dir" merge-base --is-ancestor "$head" "$2"; then
        if [ -n "$(git -C "$dir" branch --show-current)" ]; then
            git -C "$dir" merge --quiet --ff-only "$2" >&2
        else
            git -C "$dir" checkout --quiet --detach "$2" >&2
        fi
        echo "$name: fast-forwarded to $short" >&2
    else
        count=$(git -C "$dir" rev-list --count "$2..$head")
        echo "$name: at $(describe "$dir") with $count commit(s) that $short, which world.lock names, does not have"
    fi
}

# Prints the problems of all checkouts, one per line.
problems() {
    locked | while read -r repository revision; do
        problem_of "$repository" "$revision"
    done
}

# Puts the checkout of repository $1 at revision $2, dropping what is in
# the way. Commits stay on the branch they are on.
force() {
    dir=$(checkout_of "$1")
    git -C "$dir" reset --quiet --hard
    if [ -n "$(problem_of "$1" "$2")" ]; then
        git -C "$dir" checkout --quiet --detach "$2"
    fi
}

clone_missing
if [ "$mode" != local ]; then
    found=$(problems)
    if [ -n "$found" ] && [ "$mode" = locked ]; then
        echo "$found" >&2
        echo "The checkouts under world/ are not what world.lock names. Either:" >&2
        echo "  commit and push, then run scripts/bump-world.sh;" >&2
        echo "  or build them as they are, with --local;" >&2
        echo "  or drop what the lock does not have, with --force." >&2
        exit 1
    fi
    if [ -n "$found" ]; then
        echo "$found"
        echo "Changes that are not committed will be lost. Commits stay on their"
        echo "branch, which the checkout leaves; files git does not track stay."
        confirm "Put these checkouts at the commits world.lock names?" || exit 1
        locked | while read -r repository revision; do
            force "$repository" "$revision"
        done
    fi
fi

# What is built, to print now and to keep with the result.
built="$mode
wireos $(describe "$root")
$(locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    echo "$(basename "$dir") $(describe "$dir")"
done)"
echo "$built" | sed 1d

# The version of the system, which the web display shows, and by which a
# page left open knows that the server now runs another build and reloads:
# this repository's release and the commits since it, such as v0.4.0 or
# v0.4.0-3-g1a2b3c4. ViewWire would name its own otherwise, which says
# nothing of the system. A build of checkouts as they are, or of changes
# that are not committed, carries the time in UTC, so that two differ.
build_id=$(git describe --tags --always 2> /dev/null || echo unknown)
if echo "$built" | grep -q '+dirty$'; then
    build_id="$build_id-dirty.$(date -u +%H%M%SZ)"
elif [ "$mode" = local ]; then
    build_id="$build_id-local.$(date -u +%H%M%SZ)"
fi
export VIEWWIRE_BUILD_ID="$build_id"
echo "version $build_id"

# Every repository builds with the same ViewWire, this one included; see
# scripts/viewwire.sh here and in the apps' repositories.
export VIEWWIRE_DIR="$root/world/viewwire"
. scripts/viewwire.sh

# Everything is built into a directory of its own before any of it is put
# in out/bin and out/web, so that a build that fails leaves the last one
# whole. Each of the other repositories has a scripts/build.sh that adds
# what it provides: programs in bin, the web display in web.
stage="$root/out/stage"
rm -rf "$stage"
mkdir -p "$stage/bin"

echo "==> wireos"
cargo build -p wireos-server -p wireos-launcher
cp out/target/debug/wireos-server out/target/debug/wireos-launcher "$stage/bin/"
# The home apps, the orchestrator and the launcher app, are in this
# repository, and each is, as every app is, one executable that holds
# Bun and its code.
. scripts/typescript.sh
link_viewwire
for app in launcher orchestrator; do
    (cd "apps/$app" && bun build --compile --minify src/main.ts --outfile "$stage/bin/$app") > /dev/null
done
locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    echo "==> $(basename "$dir")"
    "$dir/scripts/build.sh" "$stage"
done

for program in $("$stage/bin/wireos-launcher" --list-apps | cut -d' ' -f1); do
    if [ ! -x "$stage/bin/$program" ]; then
        echo "no repository built $program, which the launcher's registry names" >&2
        exit 1
    fi
done
if [ ! -f "$stage/web/index.html" ]; then
    echo "no repository built the web display" >&2
    exit 1
fi
# A program names the source files it was compiled from. None may come
# from the copy of ViewWire that Cargo fetches for itself.
for program in "$stage"/bin/*; do
    if grep -aq 'git/checkouts/viewwire-' "$program"; then
        echo "$(basename "$program") was not built with world/viewwire" >&2
        exit 1
    fi
done

# Replaces out/bin and out/web as wholes: nothing of an earlier build
# stays, and a server that is running keeps the programs it has open.
for part in bin web; do
    rm -rf "out/$part.old"
    if [ -e "out/$part" ]; then
        mv "out/$part" "out/$part.old"
    fi
    mv "$stage/$part" "out/$part"
    rm -rf "out/$part.old"
done
rmdir "$stage"
echo "$built" > out/built.txt

echo "The system is in $root/out. Run it with:"
echo "  out/bin/wireos-server --web-dir out/web"
