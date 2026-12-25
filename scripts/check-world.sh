#!/bin/sh
# Runs the checks of every repository: this one's scripts/check.sh and
# that of each checkout under world/, as they are there. All of them use
# the ViewWire in world/viewwire, so a change there is checked against
# everything built with it before it is pushed.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh
. scripts/tools.sh

clone_missing
export VIEWWIRE_DIR="$root/world/viewwire"

echo "==> wireos at $(describe "$root")"
./scripts/check.sh
locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    echo "==> $(basename "$dir") at $(describe "$dir")"
    "$dir/scripts/check.sh"
done
echo "All checks of all repositories passed."
