#!/bin/sh
# Removes everything generated: out/, with the built system and Cargo's
# output. The next build starts from nothing.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

restore_viewwire
rm -rf out
echo "Removed $root/out."
