#!/bin/sh
# Runs the checks of every repository that scripts/make-world.sh fetched an
# app from, at the revision it was built at and with the revision of
# ViewWire it was built with. Run make-world.sh first, without --local.
set -eu

cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"

cut -d' ' -f2 world/apps.txt | sort -u | while read -r repository; do
    dir="world/src/apps/$(basename "$repository" .git)"
    echo "==> $repository"
    "$dir/scripts/check.sh"
done
