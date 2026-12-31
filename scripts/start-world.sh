#!/bin/sh
# Starts the system that scripts/make-world.sh built into out/: the
# server, in a cgroup of its own delegated to it, where it limits each
# app (docs/building-and-running.md#resource-limits). It runs in the
# foreground until it is stopped.
#
#   scripts/start-world.sh                      on 127.0.0.1:8080
#   scripts/start-world.sh --listen 0.0.0.0:80  on another address
#   scripts/start-world.sh --demo               as a public demo runs
#   scripts/start-world.sh --print              print the command only
#
# The model's key is set, for the prompt field under an app with tools
# (docs/llm-integration.md) and the home screen's field that writes
# AI-generated apps (docs/generative-apps.md), when
# .config/openrouter.toml is there: its path is passed as
# WIREOS_MODEL_CONFIG. Without one both fields are shown grayed out,
# saying that the key is missing, until a user gives their own in
# Settings > System. A WIREOS_MODEL_CONFIG in the
# environment names another file instead, and an empty one none.
#
# --demo starts the system as demo.wireos.dev runs it: the home screen
# is the launcher app, as it is by default, so that a visitor can open
# the apps, and it refuses a WIREOS_HOME that names another; and
# WIREOS_DEMO=1 has the launcher service say, as it starts, that no
# app's data is kept. A demo has no key, since every visitor's prompt
# would be paid for with the owner's key, unless --with-model asks for
# one; with it, the demo offers the cheapest models alone. Later it
# is also to leave out what a public demo must not offer, such as
# registration and login.
#
# The model is chosen in the Settings app, under System. For
# experiments, WIREOS_OPENROUTER_MODEL names another, as OpenRouter's
# ID, for the prompt field under an app and for writing apps from the
# home screen's field alike. It reaches the server as the other
# variables do.
#
# WIREOS_AGENT_TRACE=1 has the agent write each request to the model,
# its answer, and each call of a tool and its result to the log, for
# development: the log then holds the user's prompts and the apps'
# data. --demo refuses it.
#
# The background photo is kept in out/cache between starts, which the
# server makes, as an installation keeps it in /var/cache/wireos.
#
# The cgroup comes from the user's systemd manager, through
# systemd-run. Where there is none, WIREOS_LIMITS=none in the
# environment starts the server without one, and its apps without
# limits. Other variables in the environment, such as WIREOS_HOME, reach
# the server as they are.
set -eu

cd "$(dirname "$0")/.."

usage() {
    echo "usage: scripts/start-world.sh [--demo [--with-model]] [--listen ADDRESS] [--print]" >&2
    exit 2
}

listen=127.0.0.1:8080
demo=
print=
with_model=
while [ $# -gt 0 ]; do
    case "$1" in
        --demo) demo=1 ;;
        --with-model) with_model=1 ;;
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

server=out/bin/wireos-server
if [ -z "$print" ] && [ ! -x "$server" ]; then
    echo "$server is not built: run scripts/make-world.sh first" >&2
    exit 1
fi

if [ -n "$with_model" ] && [ -z "$demo" ]; then
    echo "--with-model is for --demo: without it a model is set when there is one" >&2
    exit 2
fi
if [ -n "${WIREOS_MODEL_CONFIG+set}" ]; then
    model=$WIREOS_MODEL_CONFIG
    unset WIREOS_MODEL_CONFIG
elif [ -f .config/openrouter.toml ]; then
    model=$PWD/.config/openrouter.toml
else
    model=
fi
if [ -n "$demo" ] && [ -z "$with_model" ]; then
    model=
fi

home=${WIREOS_HOME:-}
if [ -n "$demo" ]; then
    if [ -n "$home" ] && [ "$home" != launcher ]; then
        echo "--demo starts the launcher app, but WIREOS_HOME is $home" >&2
        exit 2
    fi
    home=launcher
    if [ -n "${WIREOS_AGENT_TRACE:-}" ]; then
        echo "--demo refuses WIREOS_AGENT_TRACE: a trace writes the visitors' prompts to the log" >&2
        exit 2
    fi
fi

set -- "$server" --listen "$listen" --web-dir out/web --cache-dir out/cache
if [ -n "$home" ]; then
    set -- env "WIREOS_HOME=$home" "$@"
fi
if [ -n "$demo" ]; then
    set -- env WIREOS_DEMO=1 "$@"
fi
if [ -n "$model" ]; then
    set -- env "WIREOS_MODEL_CONFIG=$model" "$@"
fi
if [ "${WIREOS_LIMITS:-}" != none ]; then
    if [ -z "$print" ]; then
        if ! command -v systemd-run >/dev/null || [ -z "${XDG_RUNTIME_DIR:-}" ]; then
            echo "The server needs a cgroup delegated to it, which the user's systemd" >&2
            echo "manager gives through systemd-run, and there is none here. Set" >&2
            echo "WIREOS_LIMITS=none to start it without one, and its apps without limits." >&2
            exit 1
        fi
    fi
    set -- systemd-run --user --scope --quiet -p Delegate=yes "$@"
fi

if [ -n "$print" ]; then
    echo "$@"
    exit 0
fi
echo "Open http://$listen/"
exec "$@"
