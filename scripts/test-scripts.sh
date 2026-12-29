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
expect "start-world.sh --demo starts the launcher app, as a demo" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS scripts/start-world.sh --demo --listen 0.0.0.0:80 --print)" \
    "$cgroup env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 0.0.0.0:80 --web-dir out/web"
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

nl='
'
installed="useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin --comment WireOS server wireos
mkdir -p /opt/wireos/system
cp -R out/bin out/web out/settings /opt/wireos/
cp -R out/images /opt/wireos/
sed s/127.0.0.1:8080/ADDRESS/ system/wireos.service > /opt/wireos/system/wireos.service
chmod -R u-s,g-s,go-w /opt/wireos
systemctl link /opt/wireos/system/wireos.service
systemctl enable --now wireos.service"
expect "install-world.sh installs into /opt/wireos and registers with commands" \
    "$(scripts/install-world.sh --print)" \
    "$(echo "$installed" | sed s/ADDRESS/127.0.0.1:8080/)"
expect "install-world.sh --demo takes the mark off the demo's line of the unit" \
    "$(scripts/install-world.sh --demo --print)" \
    "$(echo "$installed" | sed 's|ADDRESS/|127.0.0.1:8080/;s/^#demo //|')"
expect "the unit has the demo's lines, marked" \
    "$(grep -c '^#demo Environment=WIREOS_\(HOME=launcher\|DEMO=1\)$' system/wireos.service)" 2
expect "install-world.sh --listen puts the address in the unit" \
    "$(scripts/install-world.sh --listen '[::1]:8090' --print)" \
    "$(echo "$installed" | sed 's/ADDRESS/[::1]:8090/')"
status=0
scripts/install-world.sh --listen 'a/b' --print >/dev/null 2>&1 || status=$?
expect "install-world.sh refuses an address that is not one" "$status" 2
status=0
scripts/install-world.sh --bogus >/dev/null 2>&1 || status=$?
expect "install-world.sh refuses an unknown option" "$status" 2
expect "uninstall-world.sh undoes each command of install-world.sh" \
    "$(scripts/uninstall-world.sh --print)" \
    "systemctl disable --now wireos.service${nl}userdel wireos${nl}rm -rf /opt/wireos"
expect "the unit's address is the one install-world.sh replaces" \
    "$(grep -c '^ExecStart=.* --listen 127.0.0.1:8080 ' system/wireos.service)" 1
if [ "$(id -u)" != 0 ]; then
    status=0
    scripts/install-world.sh >/dev/null 2>&1 || status=$?
    expect "install-world.sh refuses to run but as root" "$status" 1
    status=0
    scripts/uninstall-world.sh >/dev/null 2>&1 || status=$?
    expect "uninstall-world.sh refuses to run but as root" "$status" 1
fi
if command -v systemd-analyze >/dev/null; then
    # The program is not there before it is installed; nothing else may
    # be wrong with the unit. What it says of the machine's own units,
    # such as an option that its systemd no longer supports, is not this
    # unit's: only lines that name this unit count.
    problems=$(systemd-analyze verify system/wireos.service 2>&1 |
        grep 'wireos' |
        grep -v 'Command /opt/wireos/bin/wireos-server is not executable' || true)
    expect "systemd-analyze verifies the unit" "$problems" ""
fi

# check-tracked.sh, on a repository of its own in a temporary directory.
repo=$(mktemp -d)
trap 'rm -rf "$repo"' EXIT
tracked() {
    status=0
    scripts/check-tracked.sh "$repo" >/dev/null 2>&1 || status=$?
    echo "$status"
}
git init -q "$repo"
mkdir -p "$repo/src" "$repo/app/node_modules/x"
echo code > "$repo/src/main.ts"
git -C "$repo" add src
expect "check-tracked.sh passes source files" "$(tracked)" 0
echo package > "$repo/app/node_modules/x/index.js"
git -C "$repo" add -f app
expect "check-tracked.sh refuses node_modules in the index" "$(tracked)" 1
git -C "$repo" rm -q -r --cached app
head -c 600000 /dev/zero > "$repo/src/big.bin"
git -C "$repo" add src
expect "check-tracked.sh refuses a large file in the index" "$(tracked)" 1
git -C "$repo" rm -q --cached src/big.bin
expect "check-tracked.sh passes once they are out of the index" "$(tracked)" 0

[ "$failed" = 0 ] || exit 1
echo "The scripts' tests passed."
