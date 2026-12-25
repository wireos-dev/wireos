#!/bin/sh
# Removes everything generated: out/, with the built system and Cargo's
# output, and what each checkout under world/ generated in itself, with
# its scripts/clean.sh. The next build starts from nothing.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    if [ -x "$dir/scripts/clean.sh" ]; then
        "$dir/scripts/clean.sh"
    fi
done
rm -rf out
echo "Removed $root/out."
