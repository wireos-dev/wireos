#!/bin/sh
# Removes everything generated: out/, with the built system and Cargo's
# output, what checking the TypeScript here installed, and what each
# checkout under world/ generated in itself, with its scripts/clean.sh. The next build starts from nothing.
#
# A server started from out/ would be left running without the files it
# serves and the programs it starts, so the script stops if one is. The
# sources of the ports of Linux software are under out/ too, in
# out/linux-ports, and are worked in: the script stops if one holds work
# that is not saved in world/linux-ports.
#
#   scripts/make-clean.sh           stop if a program from out/ is running
#                                   or a port has work that is not saved
#   scripts/make-clean.sh --force   list those, ask, and remove out/ all
#                                   the same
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
unsaved=$(unsaved_ports)
if [ -n "$running" ]; then
    echo "Running from out/:"
    echo "$running"
fi
if [ -n "$unsaved" ]; then
    echo "Not saved, in the sources of the ports under out/:"
    echo "$unsaved"
fi
if [ -n "$running$unsaved" ]; then
    if ! $force; then
        echo "Stop what runs from out/, and save the work on a port with" >&2
        echo "world/linux-ports/scripts/port.sh save NAME; or use --force." >&2
        exit 1
    fi
    confirm "Remove out/ all the same?" || exit 1
fi

locked | while read -r repository revision; do
    dir=$(checkout_of "$repository")
    if [ -x "$dir/scripts/clean.sh" ]; then
        # A repository of ports cleans its work directory, under out/.
        PORTS_WORK_DIR=$(ports_work_dir "$(basename "$dir")") "$dir/scripts/clean.sh"
    fi
done
# What Bun installed to check the packages in TypeScript here.
. scripts/typescript.sh
for package in $typescript_packages; do
    rm -rf "$package/node_modules"
done
rm -rf out
echo "Removed $root/out."
