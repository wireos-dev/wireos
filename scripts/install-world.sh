#!/bin/sh
# Installs the system that scripts/make-world.sh built into out/ as a
# service of the machine: the server, the launcher service, the apps,
# the web display, and the images of the ports, in /opt/wireos, run by
# systemd as the user wireos (docs/building-and-running.md#installing).
#
# The user wireos is the administrator's to make, before installing, and
# the script refuses to install without it:
#
#   sudo useradd --system --user-group --no-create-home --home-dir /nonexistent \
#       --shell /usr/sbin/nologin --comment "WireOS server" wireos
#
# Adding an account to the machine is a decision of its administrator's,
# who may keep accounts in a directory service or under configuration
# management, or keep its UIDs in a range; a script that adds one
# silently, as root, makes that decision for them.
#
#   sudo scripts/install-world.sh                      on 127.0.0.1:8080
#   sudo scripts/install-world.sh --listen 127.0.0.1:8090
#   sudo scripts/install-world.sh --demo               as a public demo runs
#   scripts/install-world.sh --print                   print the commands
#
# It writes files under /opt/wireos only. What it registers elsewhere,
# it registers with the system's own commands: the service with
# systemctl link and systemctl enable on the unit file in
# /opt/wireos/system. scripts/uninstall-world.sh undoes them all.
# A reverse proxy in front of the server, such as Caddy, is for the
# administrator to configure.
#
# --demo runs the system as demo.wireos.dev does, as start-world.sh
# --demo starts it: the home screen is the launcher app, whatever the
# default, so that a visitor can open the apps. Later it is also to
# leave out what a public demo must not offer, such as registration and
# login.
#
# Where the system is installed already, it is upgraded: the service is
# stopped, the files are replaced, and the service is started again.
# --print lists the commands for a machine where nothing is installed.
set -eu

cd "$(dirname "$0")/.."

usage() {
    echo "usage: scripts/install-world.sh [--demo] [--listen ADDRESS] [--print]" >&2
    exit 2
}

listen=127.0.0.1:8080
demo=
print=
while [ $# -gt 0 ]; do
    case "$1" in
        --demo) demo=1 ;;
        --listen)
            [ $# -ge 2 ] || usage
            listen=$2
            shift
            ;;
        --print) print=1 ;;
        *) usage ;;
    esac
    shift
done
case "$listen" in
    *[!0-9A-Za-z.:\[\]]* | "") echo "invalid address: $listen" >&2 && exit 2 ;;
esac

prefix=/opt/wireos
unit=wireos.service
user=wireos

run() {
    if [ -n "$print" ]; then
        echo "$@"
    else
        "$@"
    fi
}

installed=
if [ -z "$print" ]; then
    if [ "$(id -u)" != 0 ]; then
        echo "install-world.sh installs into $prefix and registers a service," >&2
        echo "so it runs as root: sudo scripts/install-world.sh" >&2
        exit 1
    fi
    if [ ! -x out/bin/wireos-server ] || [ ! -d out/web/pkg ] || [ ! -d out/settings ]; then
        echo "out/ holds no system: run scripts/make-world.sh first" >&2
        exit 1
    fi
    for tool in bwrap systemctl; do
        if ! command -v "$tool" >/dev/null; then
            echo "$tool is not installed; see docs/building-and-running.md#installing" >&2
            exit 1
        fi
    done
    if ! getent passwd "$user" >/dev/null; then
        echo "There is no user $user for the service to run as. Make it first:" >&2
        echo "  sudo useradd --system --user-group --no-create-home --home-dir /nonexistent \\" >&2
        echo "      --shell /usr/sbin/nologin --comment \"WireOS server\" $user" >&2
        exit 1
    fi
    [ -d "$prefix" ] && installed=1
fi

umask 022
if [ -n "$installed" ]; then
    if [ -n "$(systemctl list-unit-files --no-legend "$unit")" ]; then
        systemctl stop "$unit"
    fi
    rm -rf "$prefix"
fi
run mkdir -p "$prefix/system"
run cp -R out/bin out/web out/settings "$prefix/"
if [ -n "$print" ] || [ -d out/images ]; then
    run cp -R out/images "$prefix/"
fi
edit="s/127.0.0.1:8080/$listen/"
if [ -n "$demo" ]; then
    edit="$edit;s/^#demo //"
fi
if [ -n "$print" ]; then
    echo "sed $edit system/$unit > $prefix/system/$unit"
else
    sed "$edit" "system/$unit" >"$prefix/system/$unit"
fi
# Root's, and read-only to the service. No file keeps a set-user-ID or
# set-group-ID bit, which a port's image could have and which would be
# root's here.
run chmod -R u-s,g-s,go-w "$prefix"
run systemctl link "$prefix/system/$unit"
run systemctl enable --now "$unit"
if [ -z "$print" ]; then
    echo "Installed; the server listens on http://$listen/."
    echo "Its log: journalctl -u wireos"
fi
