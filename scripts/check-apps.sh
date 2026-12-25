#!/bin/sh
# Runs the checks of every repository of apps under world/, as it is
# there, with the ViewWire in world/viewwire. Run scripts/make-world.sh
# first, which checks the repositories out.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

use_world_viewwire
locked | while read -r repository revision; do
    if [ "$repository" = "$viewwire_repository" ]; then
        continue
    fi
    dir=$(checkout_of "$repository")
    echo "==> $(basename "$dir") at $(describe "$dir")"
    "$dir/scripts/check.sh"
done
