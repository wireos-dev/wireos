#!/bin/sh
# Runs the checks of every repository that scripts/make-world.sh fetched an
# app from, at the revision it was built at. Run make-world.sh first.
set -eu

cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"

cut -d' ' -f2 world/apps.txt | sort -u | while read -r repository; do
    dir="world/src/$(basename "$repository" .git)"
    echo "==> $repository"
    "$dir/scripts/check.sh"
done
