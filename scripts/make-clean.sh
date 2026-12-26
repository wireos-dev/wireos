#!/bin/sh
# Removes everything generated: out/, with the built system and Cargo's
# output, what checking the TypeScript here installed, and what each
# checkout under world/ generated in itself, with its scripts/clean.sh. The next build starts from nothing.
#
# A server started from out/ would be left running without the files it
# serves and the programs it starts, so the script stops if one is.
#
#   scripts/make-clean.sh           stop if a program from out/ is running
#   scripts/make-clean.sh --force   list those programs, ask, and remove
#                                   out/ all the same
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

force=false
case "${1:-}" in
    "") ;;
    --force) force=true ;;
    *) echo "usage: $0 [--force]" >&2; exit 2 ;;
esac

running=$(running_from_out)
if [ -n "$running" ]; then
    echo "Running from out/:"
    echo "$running"
    if ! $force; then
        echo "Stop these first, or use --force." >&2
        exit 1
    fi
    confirm "Remove out/ while these run?" || exit 1
fi

locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    if [ -x "$dir/scripts/clean.sh" ]; then
        "$dir/scripts/clean.sh"
    fi
done
# What Bun installed to check the packages in TypeScript here.
. scripts/typescript.sh
for package in $typescript_packages; do
    rm -rf "$package/node_modules"
done
rm -rf out
echo "Removed $root/out."
