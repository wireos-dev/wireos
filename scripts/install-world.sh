#!/bin/sh
# Installs the system that scripts/make-world.sh built into out/ as a
# service of the machine: the server, the launcher service, the apps,
# the web display, the images of the ports, and the generator's kit, in
# /opt/wireos, run by
# systemd as the user wireos (docs/building-and-running.md#installing).
#
# The user wireos, a system user with no home and no login shell, is
# made with useradd the first time, as a distribution's package makes the
# user of its service (Debian's caddy, postgresql, and redis do), and
# kept by the uninstallation, as theirs are: files it owns may outlive
# the installation. An administrator who keeps accounts elsewhere makes
# it before installing, and the script then uses it.
#
#   sudo scripts/install-world.sh                      on 127.0.0.1:8080
#   sudo scripts/install-world.sh --listen 127.0.0.1:8090
#   sudo scripts/install-world.sh --demo               as a public demo runs
#   sudo scripts/install-world.sh --rollback           go back a version
#   sudo scripts/install-world.sh --rollback v0.8.0    go to that version
#   scripts/install-world.sh --versions                list the versions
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
# The model's key, for the prompt field under an app with tools and for
# generating apps (docs/llm-integration.md), is the administrator's to
# put in /opt/wireos/etc/openrouter.toml, a demo's as any other's. That
# file is root's, mode 600, in a directory only root can enter, outside
# the versions, so that every version, and every upgrade and rollback,
# shares it; the unit loads it as a credential, and a restart reads it
# again. The script makes it empty the first time and never writes it
# again, and never copies the checkout's .config/openrouter.toml: a
# key is chosen for the machine, such as one with little money on it
# for a public demo, not taken from wherever the system was built. An
# empty file means no model, and the service runs without one. A file
# that an earlier version installed at /opt/wireos/config/openrouter.toml
# is moved there once, and a link left in its place for the units of
# the versions installed before, which name the old place.
#
# Each installation is a version of its own, in
# /opt/wireos/versions/TIME-VERSION, named for when it was installed and
# what make-world.sh built, with -demo after it for one installed with
# --demo, and /opt/wireos/current is a link to the one that runs, which
# the unit names. Each version keeps its own copy of the unit, with the
# address and the mode it was installed with, so that going back to a
# version goes back to how it ran too. Where the system is installed
# already, it is upgraded: the new version is copied beside the others
# while the service runs, then the link is moved and the service
# restarted, and the oldest versions beyond the last 3 are removed.
# --rollback moves the link to the version installed before the current
# one and restarts the service, as after an upgrade that went wrong;
# --rollback VERSION to the one kept that VERSION names, the whole name
# of its directory or the version at its end, such as v0.8.0 or
# v0.8.0-demo, the newest of that version if there are several.
# --versions lists them, each with its address.
# --print lists the commands for a machine where nothing is installed.
set -eu

cd "$(dirname "$0")/.."

usage() {
    echo "usage: scripts/install-world.sh [--demo] [--listen ADDRESS] [--print]" >&2
    echo "       scripts/install-world.sh --rollback [VERSION] [--print]" >&2
    echo "       scripts/install-world.sh --versions" >&2
    exit 2
}

listen=127.0.0.1:8080
demo=
print=
rollback=
wanted=
versions=
while [ $# -gt 0 ]; do
    case "$1" in
        --demo) demo=1 ;;
        --with-model)
            # Before 0.9 it asked for a model with --demo; now every
            # installation loads the key there is.
            echo "--with-model is no longer needed: every installation loads the key in /opt/wireos/etc/openrouter.toml" >&2
            ;;
        --listen)
            [ $# -ge 2 ] || usage
            listen=$2
            shift
            ;;
        --print) print=1 ;;
        --rollback)
            rollback=1
            case "${2:-}" in
                "" | -*) ;;
                *)
                    wanted=$2
                    shift
                    ;;
            esac
            ;;
        --versions) versions=1 ;;
        *) usage ;;
    esac
    shift
done
case "$listen" in
    *[!0-9A-Za-z.:\[\]]* | "") echo "invalid address: $listen" >&2 && exit 2 ;;
esac

prefix=/opt/wireos
# The model's key, which the unit names too.
key=$prefix/etc/openrouter.toml
old_key=$prefix/config/openrouter.toml
unit=wireos.service
user=wireos
# How many versions are kept, the current one included.
keep=3

run() {
    if [ -n "$print" ]; then
        echo "$@"
    else
        "$@"
    fi
}

current=$(readlink "$prefix/current" 2>/dev/null || true)
current=${current#versions/}
if [ -n "$versions" ]; then
    if [ -n "$rollback$demo$print" ] || [ "$listen" != 127.0.0.1:8080 ]; then
        usage
    fi
    # Oldest first: the names begin with the time of installation. Each
    # with the address its unit listens on.
    for name in $(ls "$prefix/versions" 2>/dev/null | sort); do
        address=$(sed -n 's/^ExecStart=.* --listen \([^ ]*\) .*/\1/p' \
            "$prefix/versions/$name/$unit" 2>/dev/null)
        line="$name  ${address:-?}"
        [ "$name" = "$current" ] && line="$line (current)"
        echo "$line"
    done
    exit 0
fi
if [ -n "$rollback" ]; then
    if [ -n "$demo" ] || [ "$listen" != 127.0.0.1:8080 ]; then
        usage
    fi
    case "$wanted" in
        *[!A-Za-z0-9._-]*) echo "invalid version: $wanted" >&2 && exit 2 ;;
    esac
    if [ -n "$print" ]; then
        echo "ln -sfn versions/${wanted:-PREVIOUS} $prefix/current"
        echo "cp $prefix/versions/${wanted:-PREVIOUS}/$unit $prefix/system/$unit"
        echo "systemctl daemon-reload"
        echo "systemctl restart $unit"
        exit 0
    fi
    if [ "$(id -u)" != 0 ]; then
        echo "install-world.sh --rollback changes $prefix, so it runs as root" >&2
        exit 1
    fi
    if [ -n "$wanted" ]; then
        # The whole name, or the newest whose version is the one wanted:
        # v0.8.1 names 20261229T140000Z-v0.8.1, and v0.8.1-demo names
        # 20261229T150000Z-v0.8.1-demo, installed with --demo.
        target=$(ls "$prefix/versions" 2>/dev/null | sort |
            awk -v wanted="$wanted" '$0 == wanted || substr($0, 18) == wanted' | tail -n 1)
    else
        # The newest version older than the current one.
        target=$(ls "$prefix/versions" 2>/dev/null | sort |
            awk -v current="$current" '$0 < current' | tail -n 1)
    fi
    if [ -z "$target" ]; then
        echo "There is no such version to go to. Those kept:" >&2
        "$0" --versions >&2
        exit 1
    fi
    if [ "$target" = "$current" ]; then
        echo "$target runs already."
        exit 0
    fi
    ln -sfn "versions/$target" "$prefix/current.new"
    mv -T "$prefix/current.new" "$prefix/current"
    echo "$prefix/current links to $target now, in place of ${current:-nothing}."
    # Its unit, with the address and the mode it was installed with. A
    # version installed before versions kept their unit has none, and
    # runs with the unit there is.
    if [ -f "$prefix/versions/$target/$unit" ]; then
        cp "$prefix/versions/$target/$unit" "$prefix/system/$unit"
        systemctl daemon-reload
        echo "Its unit, with the address and the mode it was installed with:"
        echo "  $(sed -n 's/^ExecStart=//p' "$prefix/system/$unit")"
        grep '^Environment=WIREOS_DEMO=1' "$prefix/system/$unit" >/dev/null &&
            echo "  as a public demo (--demo)"
    fi
    echo "Restarting the service: systemctl restart $unit. Every open"
    echo "session ends, and its apps with it; the web pages connect again."
    systemctl restart "$unit"
    echo "Rolled back: the server runs $target."
    echo "Its log: journalctl -u wireos"
    echo "The versions kept: scripts/install-world.sh --versions"
    exit 0
fi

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
    [ -d "$prefix" ] && installed=1
fi

version=$(cat out/version.txt 2>/dev/null || echo unknown)
# The name of a directory: what make-world.sh names a version has
# letters, digits, dots, and dashes only, and anything else is replaced.
version="$(date -u +%Y%m%dT%H%M%SZ)-$(echo "$version" | tr -c 'A-Za-z0-9.\n-' _)"
if [ -n "$demo" ]; then
    version="$version-demo"
fi
target="$prefix/versions/$version"

umask 022
# The user the service runs as, made the first time; --print lists it
# for a machine where nothing is installed.
if [ -n "$print" ] || ! getent passwd "$user" >/dev/null; then
    run useradd --system --user-group --no-create-home --home-dir /nonexistent \
        --shell /usr/sbin/nologin --comment WireOS "$user"
    [ -n "$print" ] || echo "Made the system user $user, which the service runs as."
fi
run mkdir -p "$target" "$prefix/system"
run cp -R out/bin out/web out/settings "$target/"
if [ -n "$print" ] || [ -d out/images ]; then
    run cp -R out/images "$target/"
fi
# The generator's kit, which the launcher service finds beside bin/.
# Without it, no app is generated, and the rest runs.
if [ -n "$print" ] || [ -d out/generator ]; then
    run cp -R out/generator "$target/"
else
    echo "out/generator is not there: this version generates no app" >&2
fi
# The model's key: root's directory, made or made root's again on each
# installation, and the file in it, which only the administrator
# writes once it is there.
run install -d -m 700 -o root -g root "$prefix/etc"
if [ -z "$print" ] && [ -f "$old_key" ] && [ ! -L "$old_key" ]; then
    if [ -e "$key" ] || [ -L "$key" ]; then
        echo "Both $old_key and $key are there; $key is used," >&2
        echo "and $old_key is left as it is: remove it once it is not needed." >&2
    else
        # The same file system: mode and owner are kept.
        mv "$old_key" "$key"
        # The units of the versions installed before name the old place,
        # and systemd follows the link.
        ln -s ../etc/openrouter.toml "$old_key"
        echo "Moved the model's key from $old_key to $key, where it is kept from now on."
    fi
fi
if [ -n "$print" ] || { [ ! -e "$key" ] && [ ! -L "$key" ]; }; then
    run install -m 600 -o root -g root /dev/null "$key"
    [ -n "$print" ] || echo "Made $key, empty: there is no model until a key is put there."
fi
edit="s/127.0.0.1:8080/$listen/"
if [ -n "$demo" ]; then
    edit="$edit;s/^#demo //"
fi
if [ -n "$print" ]; then
    echo "sed $edit system/$unit > $target/$unit"
else
    sed "$edit" "system/$unit" >"$target/$unit"
fi
run cp "$target/$unit" "$prefix/system/$unit"
# Root's, and read-only to the service. No file keeps a set-user-ID or
# set-group-ID bit, which a port's image could have and which would be
# root's here.
run chmod -R u-s,g-s,go-w "$target" "$prefix/system"
# A system installed before versions were kept has its files at the
# top of /opt/wireos; they go once the service no longer runs them.
if [ -n "$installed" ] && [ -d "$prefix/bin" ]; then
    systemctl stop "$unit" 2>/dev/null || true
    rm -rf "$prefix/bin" "$prefix/web" "$prefix/settings" "$prefix/images"
fi
# The link is replaced in one rename, so that it always names a whole
# version.
run ln -sfn "versions/$version" "$prefix/current.new"
run mv -T "$prefix/current.new" "$prefix/current"
run systemctl link "$prefix/system/$unit"
run systemctl enable "$unit"
if [ -n "$installed" ] && [ -z "$print" ]; then
    echo "Restarting the service: systemctl restart $unit. Every open"
    echo "session ends, and its apps with it; the web pages connect again."
fi
run systemctl restart "$unit"
if [ -z "$print" ]; then
    # The oldest versions beyond the last $keep go, never the current one.
    ls "$prefix/versions" | sort | head -n "-$keep" | while read -r old; do
        [ "$old" = "$version" ] || rm -rf "${prefix:?}/versions/$old"
    done
    echo "Installed $version; the server listens on http://$listen/."
    if [ ! -s "$key" ]; then
        echo "There is no OpenRouter API key: put one in $key, then restart the"
        echo "service (docs/building-and-running.md#the-models-key)."
    fi
    echo "Its log: journalctl -u wireos"
    echo "Back to the version before: sudo scripts/install-world.sh --rollback"
fi
