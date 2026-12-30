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
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG= scripts/start-world.sh --print)" \
    "$cgroup $server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh --demo starts the launcher app, as a demo" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG= scripts/start-world.sh --demo --listen 0.0.0.0:80 --print)" \
    "$cgroup env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 0.0.0.0:80 --web-dir out/web"
expect "start-world.sh without limits needs no systemd-run" \
    "$(env -u WIREOS_HOME WIREOS_LIMITS=none WIREOS_MODEL_CONFIG= scripts/start-world.sh --print)" \
    "$server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh passes WIREOS_HOME on" \
    "$(env -u WIREOS_LIMITS WIREOS_HOME=orchestrator WIREOS_MODEL_CONFIG= scripts/start-world.sh --print)" \
    "$cgroup env WIREOS_HOME=orchestrator $server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh passes the model's settings on" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG=/x/openrouter.toml scripts/start-world.sh --print)" \
    "$cgroup env WIREOS_MODEL_CONFIG=/x/openrouter.toml $server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh --demo sets no model" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG=/x/openrouter.toml scripts/start-world.sh --demo --print)" \
    "$cgroup env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 127.0.0.1:8080 --web-dir out/web"
expect "start-world.sh --demo --with-model sets one" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG=/x/openrouter.toml scripts/start-world.sh --demo --with-model --print)" \
    "$cgroup env WIREOS_MODEL_CONFIG=/x/openrouter.toml env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 127.0.0.1:8080 --web-dir out/web"
status=0
scripts/start-world.sh --with-model --print >/dev/null 2>&1 || status=$?
expect "start-world.sh refuses --with-model without --demo" "$status" 2
status=0
env WIREOS_HOME=orchestrator scripts/start-world.sh --demo --print >/dev/null 2>&1 || status=$?
expect "start-world.sh --demo refuses another home app" "$status" 2
status=0
env -u WIREOS_HOME WIREOS_AGENT_TRACE=1 scripts/start-world.sh --demo --print >/dev/null 2>&1 || status=$?
expect "start-world.sh --demo refuses the agent's trace" "$status" 2
status=0
scripts/start-world.sh --bogus >/dev/null 2>&1 || status=$?
expect "start-world.sh refuses an unknown option" "$status" 2

nl='
'
installed="useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin --comment WireOS wireos
mkdir -p /opt/wireos/versions/V /opt/wireos/system
cp -R out/bin out/web out/settings /opt/wireos/versions/V/
cp -R out/images /opt/wireos/versions/V/
cp -R out/generator /opt/wireos/versions/V/
install -d -m 700 -o root -g root /opt/wireos/etc
install -m 600 -o root -g root /dev/null /opt/wireos/etc/openrouter.toml
sed s/127.0.0.1:8080/ADDRESS/ system/wireos.service > /opt/wireos/versions/V/wireos.service
cp /opt/wireos/versions/V/wireos.service /opt/wireos/system/wireos.service
chmod -R u-s,g-s,go-w /opt/wireos/versions/V /opt/wireos/system
ln -sfn versions/V /opt/wireos/current.new
mv -T /opt/wireos/current.new /opt/wireos/current
systemctl link /opt/wireos/system/wireos.service
systemctl enable wireos.service
systemctl restart wireos.service"
# The commands of install-world.sh --print, with the name of the version,
# which has the time in it, as V, and V-demo for one installed with --demo.
install_print() {
    scripts/install-world.sh "$@" --print 2>/dev/null |
        sed -E 's|versions/[0-9]{8}T[0-9]{6}Z-[A-Za-z0-9._-]+-demo|versions/V-demo|g;
            s|versions/[0-9]{8}T[0-9]{6}Z-[A-Za-z0-9._-]+|versions/V|g'
}
expect "install-world.sh installs a version into /opt/wireos and registers with commands" \
    "$(install_print)" \
    "$(echo "$installed" | sed s/ADDRESS/127.0.0.1:8080/)"
expect "install-world.sh --demo takes the mark off the demo's line of the unit" \
    "$(install_print --demo)" \
    "$(echo "$installed" | sed 's|ADDRESS/|127.0.0.1:8080/;s/^#demo //|;s|versions/V|versions/V-demo|g')"
expect "the unit has the demo's lines, marked" \
    "$(grep -c '^#demo Environment=WIREOS_\(HOME=launcher\|DEMO=1\)$' system/wireos.service)" 2
expect "install-world.sh never copies the checkout's key" \
    "$(install_print | grep -c '\.config')" 0
expect "the unit loads the model's key, and an empty file in its place when there is none" \
    "$(grep -c '^\(LoadCredential=openrouter.toml:/opt/wireos/etc/openrouter.toml\|SetCredential=openrouter.toml:# No key: put one in /opt/wireos/etc/openrouter.toml\|Environment=WIREOS_MODEL_CONFIG=%d/openrouter.toml\)$' system/wireos.service)" 3
expect "the unit loads the key before its fallback" \
    "$(grep -o '^[A-Za-z]*Credential=' system/wireos.service | tr '\n' ' ')" \
    "LoadCredential= SetCredential= "
expect "install-world.sh --with-model is a no-op" \
    "$(install_print --demo --with-model)" "$(install_print --demo)"
expect "install-world.sh --with-model says it is no longer needed" \
    "$(scripts/install-world.sh --with-model --print 2>&1 >/dev/null)" \
    "--with-model is no longer needed: every installation loads the key in /opt/wireos/etc/openrouter.toml"
expect "install-world.sh --demo --listen combines both" \
    "$(install_print --demo --listen 0.0.0.0:80)" \
    "$(echo "$installed" | sed 's|ADDRESS/|0.0.0.0:80/;s/^#demo //|;s|versions/V|versions/V-demo|g')"
expect "install-world.sh --listen puts the address in the unit" \
    "$(install_print --listen '[::1]:8090')" \
    "$(echo "$installed" | sed 's/ADDRESS/[::1]:8090/')"
status=0
scripts/install-world.sh --listen 'a/b' --print >/dev/null 2>&1 || status=$?
expect "install-world.sh refuses an address that is not one" "$status" 2
status=0
scripts/install-world.sh --bogus >/dev/null 2>&1 || status=$?
expect "install-world.sh refuses an unknown option" "$status" 2
expect "install-world.sh --rollback moves the link back and restarts" \
    "$(scripts/install-world.sh --rollback --print)" \
    "ln -sfn versions/PREVIOUS /opt/wireos/current${nl}cp /opt/wireos/versions/PREVIOUS/wireos.service /opt/wireos/system/wireos.service${nl}systemctl daemon-reload${nl}systemctl restart wireos.service"
expect "install-world.sh --rollback VERSION goes to that version" \
    "$(scripts/install-world.sh --rollback v0.8.0 --print)" \
    "ln -sfn versions/v0.8.0 /opt/wireos/current${nl}cp /opt/wireos/versions/v0.8.0/wireos.service /opt/wireos/system/wireos.service${nl}systemctl daemon-reload${nl}systemctl restart wireos.service"
status=0
scripts/install-world.sh --rollback 'v0/../x' --print >/dev/null 2>&1 || status=$?
expect "install-world.sh --rollback refuses a version that is no name" "$status" 2
status=0
scripts/install-world.sh --versions --print >/dev/null 2>&1 || status=$?
expect "install-world.sh --versions takes no other option" "$status" 2
status=0
scripts/install-world.sh --rollback --demo --print >/dev/null 2>&1 || status=$?
expect "install-world.sh --rollback takes no option of an installation" "$status" 2
expect "the unit runs the current version" \
    "$(grep -c '^ExecStart=/opt/wireos/current/bin/wireos-server .* --web-dir /opt/wireos/current/web$' system/wireos.service)" 1
expect "uninstall-world.sh undoes each command of install-world.sh" \
    "$(scripts/uninstall-world.sh --print)" \
    "systemctl disable --now wireos.service${nl}rm -rf /opt/wireos"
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
        grep -v 'Command /opt/wireos/current/bin/wireos-server is not executable' || true)
    expect "systemd-analyze verifies the unit" "$problems" ""
    # And with the lines install-world.sh takes the mark off, in a unit
    # of the same name elsewhere.
    unit_dir=$(mktemp -d)
    sed 's/^#demo //' system/wireos.service >"$unit_dir/wireos.service"
    problems=$(systemd-analyze verify "$unit_dir/wireos.service" 2>&1 |
        grep 'wireos' |
        grep -v 'Command /opt/wireos/current/bin/wireos-server is not executable' || true)
    rm -rf "$unit_dir"
    expect "systemd-analyze verifies the unit as a demo" "$problems" ""
fi

# install-world.sh for real, in a user namespace with a fake /opt.
scripts/test-install-world.sh || failed=1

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
mkdir -p "$repo/.config"
echo '*' > "$repo/.config/.gitignore"
echo notes > "$repo/.config/README.md"
echo 'api_key = "sk-or-v1-replace-with-your-key"' > "$repo/.config/openrouter.toml.example"
git -C "$repo" add -f .config
expect "check-tracked.sh passes the skeleton of .config" "$(tracked)" 0
echo 'api_key = "sk-or-v1-secret"' > "$repo/.config/openrouter.toml"
git -C "$repo" add -f .config/openrouter.toml
expect "check-tracked.sh refuses a key in .config" "$(tracked)" 1
git -C "$repo" rm -q --cached .config/openrouter.toml
expect "check-tracked.sh passes once the key is out of the index" "$(tracked)" 0

[ "$failed" = 0 ] || exit 1
echo "The scripts' tests passed."
