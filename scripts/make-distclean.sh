#!/bin/sh
# Removes everything that is not part of this repository: out/, as
# scripts/make-clean.sh does, and world/, the checkouts of the other
# repositories. Those are worked in, so the script stops if one of them
# holds something that is nowhere else: changes that are not committed,
# files git does not track, stashes, or commits that are not pushed.
#
#   scripts/make-distclean.sh           stop if anything would be lost
#   scripts/make-distclean.sh --force   list what would be lost, ask, and
#                                       remove it all the same
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

force=false
case "${1:-}" in
    "") ;;
    --force) force=true ;;
    *) echo "usage: $0 [--force]" >&2; exit 2 ;;
esac

# Prints what only the checkout in directory $1 holds, one line each.
only_in() {
    name=$(basename "$1")
    count=$(git -C "$1" status --porcelain | wc -l | tr -d ' ')
    if [ "$count" != 0 ]; then
        echo "$name: $count file(s) changed or not tracked"
    fi
    count=$(git -C "$1" stash list | wc -l | tr -d ' ')
    if [ "$count" != 0 ]; then
        echo "$name: $count stash(es)"
    fi
    count=$(git -C "$1" rev-list --count HEAD --branches --not --remotes)
    if [ "$count" != 0 ]; then
        echo "$name: $count commit(s) that are not pushed"
    fi
}

found=$(for dir in world/viewwire world/apps/*/; do
    if [ -e "$dir/.git" ]; then
        only_in "$dir"
    fi
done)
if [ -n "$found" ]; then
    echo "$found"
    if ! $force; then
        echo "Removing world/ would lose these. Push or commit them, or use --force." >&2
        exit 1
    fi
    confirm "Remove world/ and lose these?" || exit 1
fi
rm -rf out world
echo "Removed $root/out and $root/world."
