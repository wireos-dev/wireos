#!/bin/sh
# Moves world.lock forward: to the newest commit of the main branch of
# every repository it names, as GitHub has it. Cargo.toml and Cargo.lock
# follow for ViewWire. The result is checked with scripts/check.sh and
# committed; nothing is pushed.
#
#   scripts/bump-world.sh
#
# To move one repository only, or to a commit that is not the newest, edit
# world.lock by hand; for ViewWire, change the revision in Cargo.toml too,
# which a test compares with the lock.
set -eu

cd "$(dirname "$0")/.."

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "this repository has changes that are not committed" >&2
    exit 1
fi

# Applies the sed expression $1 to file $2. GNU and BSD sed disagree on
# how to change a file in place.
replace() {
    sed "$1" "$2" > "$2.new"
    mv "$2.new" "$2"
}

viewwire_repository=https://github.com/wireos-dev/viewwire
summary=
while read -r repository old; do
    case "$repository" in
        "#"* | "") continue ;;
    esac
    new=$(git ls-remote "$repository" refs/heads/main | cut -f1)
    if [ -z "$new" ]; then
        echo "$repository has no main branch" >&2
        exit 1
    fi
    name=$(basename "$repository" .git)
    if [ "$new" = "$old" ]; then
        echo "$name: already at $(echo "$new" | cut -c1-7)"
        continue
    fi
    echo "$name: $(echo "$old" | cut -c1-7) -> $(echo "$new" | cut -c1-7)"
    replace "s|^$repository $old\$|$repository $new|" world.lock
    summary="$summary $name"
    if [ "$repository" = "$viewwire_repository" ]; then
        replace "s|\(git = \"$repository\", rev = \"\)$old\"|\1$new\"|" Cargo.toml
        # Brings Cargo.lock up to date with Cargo.toml.
        cargo fetch --quiet
    fi
done < world.lock

if [ -z "$summary" ]; then
    exit 0
fi
./scripts/check.sh
git commit --quiet --all --message "Move to the newest$(echo "$summary" | sed 's/ /, /g; s/^,//')"
echo "Committed $(git log --oneline -1)"
echo "Build and try it with scripts/make-world.sh, then push."
