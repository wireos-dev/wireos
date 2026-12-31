#!/bin/sh
# Undoes scripts/install-world.sh: stops and disables the service, which
# removes the links that systemctl link and systemctl enable made, and
# removes /opt/wireos. Nothing of the installation is left behind but
# the user wireos, which stays, as a distribution's package leaves the
# user of its service: files it owns may outlive the installation, and
# a UID used again would own them. sudo userdel wireos removes it.
# What the service wrote to the journal is the service's data, and stays
# until the journal rotates it away; so does the cache systemd made for
# it, /var/cache/wireos, the background photo as downloaded, which the
# next installation uses again, and sudo rm -rf /var/cache/wireos
# removes.
#
#   sudo scripts/uninstall-world.sh
#   scripts/uninstall-world.sh --print   print the commands
#
# --print lists the commands for a machine where everything is
# installed; otherwise what is not there is skipped.
set -eu

usage() {
    echo "usage: scripts/uninstall-world.sh [--print]" >&2
    exit 2
}

print=
while [ $# -gt 0 ]; do
    case "$1" in
        --print) print=1 ;;
        *) usage ;;
    esac
    shift
done

prefix=/opt/wireos
unit=wireos.service
user=wireos
# The unit's CacheDirectory=.
cache=/var/cache/wireos

run() {
    if [ -n "$print" ]; then
        echo "$@"
    else
        "$@"
    fi
}

if [ -z "$print" ] && [ "$(id -u)" != 0 ]; then
    echo "uninstall-world.sh removes a service and $prefix, so it" >&2
    echo "runs as root: sudo scripts/uninstall-world.sh" >&2
    exit 1
fi

if [ -n "$print" ] || [ -n "$(systemctl list-unit-files --no-legend "$unit")" ]; then
    run systemctl disable --now "$unit"
fi
if [ -n "$print" ] || [ -e "$prefix" ]; then
    run rm -rf "$prefix"
fi
if [ -z "$print" ] && [ -e "$cache" ]; then
    echo "The service's cache $cache stays, as its journal does: sudo rm -rf $cache removes it."
fi
if [ -z "$print" ] && getent passwd "$user" >/dev/null; then
    echo "The user $user stays, as a package leaves the user of its service: sudo userdel $user removes it."
fi
