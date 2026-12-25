#!/bin/sh
# Builds the whole system from source into out/: the server, the launcher,
# every app in the launcher's registry, and ViewWire's web display.
#
# The other repositories are checked out under world/, and are cloned
# there if they are missing. They are ordinary checkouts, to work in. All
# of the system is built with world/viewwire, whatever revision of
# ViewWire a repository asks for.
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
        count=$(git -C "$dir" status --porcelain --untracked-files=no | wc -l)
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

use_world_viewwire

# Everything is built before any of it is put in out/, so that a build
# that fails leaves the last one whole.
echo "==> server and launcher"
cargo build --config "$viewwire_config" -p wireos-server -p wireos-launcher
programs="wireos-server wireos-launcher"
apps=$(out/target/debug/wireos-launcher --list-apps)
for program in $(echo "$apps" | cut -d' ' -f1); do
    repository=$(echo "$apps" | sed -n "s|^$program ||p")
    dir=$(checkout_of "$repository")
    if [ ! -d "$dir" ]; then
        echo "world.lock does not name $repository, which $program is built from" >&2
        exit 1
    fi
    echo "==> $program"
    (cd "$dir" && cargo build -p "$program")
    programs="$programs $program"
done
echo "==> web display"
world/viewwire/scripts/build-web.sh

# A program names the source files it was compiled from. None may come
# from the copy of ViewWire that Cargo fetches for itself.
for program in $programs; do
    if grep -aq 'git/checkouts/viewwire-' "out/target/debug/$program"; then
        echo "$program was not built with world/viewwire" >&2
        exit 1
    fi
done

# Replaces out/bin and out/web as wholes: nothing of an earlier build
# stays, and a server that is running keeps the programs it has open.
rm -rf out/bin.new out/web.new out/bin.old out/web.old
mkdir out/bin.new
for program in $programs; do
    cp "out/target/debug/$program" out/bin.new/
done
cp -R world/viewwire/web out/web.new
for part in bin web; do
    if [ -e "out/$part" ]; then
        mv "out/$part" "out/$part.old"
    fi
    mv "out/$part.new" "out/$part"
    rm -rf "out/$part.old"
done
echo "$built" > out/built.txt

echo "The system is in $root/out. Run it with:"
echo "  out/bin/wireos-server --web-dir out/web"
