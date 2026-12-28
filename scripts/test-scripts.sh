#!/bin/sh
# Tests of the scripts here that run without building anything.
# scripts/check.sh runs it.
set -eu

cd "$(dirname "$0")/.."

failed=0
expect() {
    if [ "$2" != "$3" ]; then
        echo "FAILED: $1" >&2
        echo "  expected: $3" >&2
        echo "  got:      $2" >&2
        failed=1
    fi
}

server="out/bin/wireos-server"
cgroup="systemd-run --user --scope --quiet -p Delegate=yes"

expect "start-world.sh starts the server in a delegated cgroup" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS scripts/start-world.sh --print)" \
    "$cgroup $server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh --demo starts the launcher app" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS scripts/start-world.sh --demo --listen 0.0.0.0:80 --print)" \
    "$cgroup env WIREOS_HOME=launcher $server --listen 0.0.0.0:80 --web-dir out/web"
expect "start-world.sh without limits needs no systemd-run" \
    "$(env -u WIREOS_HOME WIREOS_LIMITS=none scripts/start-world.sh --print)" \
    "$server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh passes WIREOS_HOME on" \
    "$(env -u WIREOS_LIMITS WIREOS_HOME=orchestrator scripts/start-world.sh --print)" \
    "$cgroup env WIREOS_HOME=orchestrator $server --listen 127.0.0.1:8080 --web-dir out/web"
status=0
env WIREOS_HOME=orchestrator scripts/start-world.sh --demo --print >/dev/null 2>&1 || status=$?
expect "start-world.sh --demo refuses another home app" "$status" 2
status=0
scripts/start-world.sh --bogus >/dev/null 2>&1 || status=$?
expect "start-world.sh refuses an unknown option" "$status" 2

if command -v systemd-analyze >/dev/null; then
    # The program is not there before it is installed; nothing else may
    # be wrong with the unit.
    problems=$(systemd-analyze verify system/wireos.service 2>&1 |
        grep -v 'Command /opt/wireos/bin/wireos-server is not executable' || true)
    expect "systemd-analyze verifies the unit" "$problems" ""
fi

[ "$failed" = 0 ] || exit 1
echo "The scripts' tests passed."
