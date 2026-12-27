#!/bin/sh
# Builds ports into out/images: the tool for working on a port. A port
# is named with its repository, as REPOSITORY/NAME: linux-ports/st is
# the port st of world/linux-ports, the ports of Linux software, which
# is the one repository of ports there is.
#
#   scripts/make-ports.sh linux-ports/st...   build these ports
#   scripts/make-ports.sh --force PORT...     build them even if they
#                                             are up to date
#   scripts/make-ports.sh --list              every port of every
#                                             repository of ports, and
#                                             whether its image is built
#                                             and up to date
#
# scripts/make-world.sh builds the ports that the launcher service's
# registry names, with the rest of the system. This script builds any
# port, and nothing else: one that is not in the registry yet, or one
# that is being worked on, without building the system again.
#
#   world/linux-ports/scripts/port.sh fetch st    # and patch st
#   ... edit and commit in out/linux-ports/st/source ...
#   world/linux-ports/scripts/port.sh save st
#   scripts/make-ports.sh linux-ports/st
#
# The image of a port is out/images/REPOSITORY/NAME, and takes the place
# of the one before in one step: the Terminal opened next runs the new
# one, without a new server. The sources and the builds are in
# out/REPOSITORY/NAME. A port whose inputs have not changed is not
# built again; its repository decides what the inputs are.
#
# The checkouts are built as they are, as scripts/make-world.sh --local
# builds them: world.lock is not looked at, since a port that is worked
# on is ahead of it. A port is built with the ViewWire in world/viewwire.
# Building needs podman, and the network the first time.
set -eu

cd "$(dirname "$0")/.."
. scripts/world.sh

usage() {
    echo "usage: $0 [--force] REPOSITORY/NAME... | --list" >&2
    echo "A port is named with its repository, such as linux-ports/st." >&2
    exit 2
}

known=$(ports_repositories | tr '\n' ' ')

force=
list=false
ports=
for argument in "$@"; do
    case "$argument" in
        --force) force=--force ;;
        --list) list=true ;;
        -*) usage ;;
        */*/* | /* | */) usage ;;
        */*)
            case " $known" in
                *" ${argument%%/*} "*) ports="$ports $argument" ;;
                *)
                    echo "${argument%%/*} is not a repository of ports: world.lock names ${known:-none}" >&2
                    exit 2
                    ;;
            esac
            ;;
        *)
            echo "$argument does not say which repository the port is in: name it as REPOSITORY/NAME, such as linux-ports/st" >&2
            echo "The repositories of ports that world.lock names: ${known:-none}" >&2
            exit 2
            ;;
    esac
done
if $list; then
    [ -z "$ports$force" ] || usage
elif [ -z "$ports" ]; then
    usage
fi

clone_missing
export VIEWWIRE_DIR="$root/world/viewwire"

if $list; then
    for repository in $known; do
        PORTS_WORK_DIR=$(ports_work_dir "$repository") \
            "$root/world/$repository/scripts/build.sh" --list "$root/out" |
            sed "s|^|$repository/|"
    done
    exit
fi

echo "viewwire $(describe "$root/world/viewwire")"
for repository in $known; do
    # The names of this repository's ports, as it knows them.
    names=
    for port in $ports; do
        case "$port" in
            "$repository"/*) names="$names ${port#*/}" ;;
        esac
    done
    [ -n "$names" ] || continue
    echo "$repository $(describe "$root/world/$repository")"
    # shellcheck disable=SC2086 # One option or none, and names without a space.
    PORTS_WORK_DIR=$(ports_work_dir "$repository") \
        "$root/world/$repository/scripts/build.sh" $force "$root/out" $names
done
