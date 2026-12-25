#!/bin/sh
# Shows where all four repositories stand: for each, its branch, the
# commit it is at, how that compares with world.lock and with its branch
# on GitHub, and the files that are changed or not tracked. Changes
# nothing, and builds nothing.
#
#   scripts/status-world.sh           # as of the last fetch
#   scripts/status-world.sh --fetch   # asks GitHub first
#
# The exit status is 1 if a checkout is missing, has changes that are not
# committed, or is at another commit than the lock names, which is when
# scripts/make-world.sh without an option would stop.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

fetch=
case "${1:-}" in
    "") ;;
    --fetch) fetch=1 ;;
    *)
        echo "usage: scripts/status-world.sh [--fetch]" >&2
        exit 2
        ;;
esac

# Prints how the checkout in directory $1 compares with its upstream
# branch, or nothing if it is the same.
against_upstream() {
    if ! git -C "$1" rev-parse --quiet --verify '@{upstream}' >/dev/null 2>&1; then
        echo ", no upstream branch"
        return
    fi
    ahead=$(git -C "$1" rev-list --count '@{upstream}..HEAD')
    behind=$(git -C "$1" rev-list --count 'HEAD..@{upstream}')
    if [ "$ahead" -gt 0 ]; then
        printf ', %s to push' "$ahead"
    fi
    if [ "$behind" -gt 0 ]; then
        printf ', %s behind' "$behind"
    fi
    echo
}

# Prints the status of the checkout in directory $1, named $2. $3 is the
# revision the lock names for it, or empty for this repository.
show() {
    if [ -n "$fetch" ]; then
        git -C "$1" fetch --quiet origin || echo "$2: cannot fetch" >&2
    fi
    branch=$(git -C "$1" symbolic-ref --quiet --short HEAD || echo "no branch")
    line="$(describe "$1") $branch$(against_upstream "$1")"
    if [ -n "$3" ]; then
        if [ "$(git -C "$1" rev-parse HEAD)" = "$3" ]; then
            line="$line, as locked"
        else
            line="$line, lock names $(echo "$3" | cut -c1-7)"
            differs=1
        fi
    fi
    printf '%-13s %s\n' "$2" "$line"
    # Files git does not track are shown too, though they do not count as
    # changes for the lock.
    git -C "$1" status --short | sed 's/^/    /'
}

differs=
show "$root" wireos ""
# Read from a file, not a pipe, so that `differs` is set in this shell.
lines=$(mktemp)
trap 'rm -f "$lines"' EXIT
locked > "$lines"
while read -r repository revision; do
    dir=$(checkout_of "$repository")
    name=$(basename "$dir")
    if [ ! -e "$dir/.git" ]; then
        printf '%-13s %s\n' "$name" "not checked out; scripts/make-world.sh clones it"
        differs=1
        continue
    fi
    show "$dir" "$name" "$revision"
    if is_dirty "$dir"; then
        differs=1
    fi
done < "$lines"

if [ -n "$differs" ]; then
    exit 1
fi
