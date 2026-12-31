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
    "$cgroup $server --listen 127.0.0.1:8080 --web-dir out/web --cache-dir out/cache"
expect "start-world.sh --demo starts the launcher app, as a demo" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG= scripts/start-world.sh --demo --listen 0.0.0.0:80 --print)" \
    "$cgroup env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 0.0.0.0:80 --web-dir out/web --cache-dir out/cache"
expect "start-world.sh without limits needs no systemd-run" \
    "$(env -u WIREOS_HOME WIREOS_LIMITS=none WIREOS_MODEL_CONFIG= scripts/start-world.sh --print)" \
    "$server --listen 127.0.0.1:8080 --web-dir out/web --cache-dir out/cache"
expect "start-world.sh passes WIREOS_HOME on" \
    "$(env -u WIREOS_LIMITS WIREOS_HOME=orchestrator WIREOS_MODEL_CONFIG= scripts/start-world.sh --print)" \
    "$cgroup env WIREOS_HOME=orchestrator $server --listen 127.0.0.1:8080 --web-dir out/web --cache-dir out/cache"
expect "start-world.sh passes the model's settings on" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG=/x/openrouter.toml scripts/start-world.sh --print)" \
    "$cgroup env WIREOS_MODEL_CONFIG=/x/openrouter.toml $server --listen 127.0.0.1:8080 --web-dir out/web --cache-dir out/cache"
expect "start-world.sh --demo sets no model" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG=/x/openrouter.toml scripts/start-world.sh --demo --print)" \
    "$cgroup env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 127.0.0.1:8080 --web-dir out/web --cache-dir out/cache"
expect "start-world.sh --demo --with-model sets one" \
    "$(env -u WIREOS_HOME -u WIREOS_LIMITS WIREOS_MODEL_CONFIG=/x/openrouter.toml scripts/start-world.sh --demo --with-model --print)" \
    "$cgroup env WIREOS_MODEL_CONFIG=/x/openrouter.toml env WIREOS_DEMO=1 env WIREOS_HOME=launcher $server --listen 127.0.0.1:8080 --web-dir out/web --cache-dir out/cache"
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

# make-world.sh --release and checkout-release.sh, on fake repositories
# in a temporary directory: an origin of wireos, of demo-apps, and of
# linux-ports, and a clone of wireos whose world/ the scripts fill. The
# commit of wireos tagged v1.0.0 holds, as every release does, its own
# make-world.sh, here one that says how it was called and builds
# nothing; main holds the scripts under test.
fake=$(mktemp -d)
trap 'rm -rf "$repo" "$fake"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com
# Commits a change to file $2 in the repository in directory $1, and
# prints the commit.
fake_commit() {
    echo "$2 $(date +%s%N)" >>"$1/$2"
    git -C "$1" add -A
    git -C "$1" commit -q -m "$2"
    git -C "$1" rev-parse HEAD
}
# Tags commit $3 of the repository in directory $1 v$2, as
# release-world.sh does.
fake_tag() {
    git -C "$1" tag --annotate "v$2" --message "WireOS $2" "$3"
}
# Writes a world.lock in the repository in directory $1 that names
# commit $2 of demo-apps and $3 of linux-ports.
fake_lock() {
    printf '# A comment\n%s %s\n%s %s\n' \
        "$fake/origin/demo-apps" "$2" "$fake/origin/linux-ports" "$3" >"$1/world.lock"
}
for name in demo-apps linux-ports wireos; do
    git init -q -b main "$fake/origin/$name"
done
apps_a=$(fake_commit "$fake/origin/demo-apps" a)
ports_a=$(fake_commit "$fake/origin/linux-ports" a)
mkdir -p "$fake/origin/wireos/scripts"
printf '#!/bin/sh\necho "the release built with: $*"\n' >"$fake/origin/wireos/scripts/make-world.sh"
chmod +x "$fake/origin/wireos/scripts/make-world.sh"
fake_lock "$fake/origin/wireos" "$apps_a" "$ports_a"
wireos_a=$(fake_commit "$fake/origin/wireos" release)
for name in demo-apps linux-ports; do
    fake_tag "$fake/origin/$name" 1.0.0 HEAD
done
fake_tag "$fake/origin/wireos" 1.0.0 HEAD
apps_b=$(fake_commit "$fake/origin/demo-apps" b)
ports_b=$(fake_commit "$fake/origin/linux-ports" b)
cp scripts/make-world.sh scripts/checkout-release.sh scripts/world.sh "$fake/origin/wireos/scripts/"
fake_lock "$fake/origin/wireos" "$apps_b" "$ports_b"
wireos_b=$(fake_commit "$fake/origin/wireos" main)
git clone -q "$fake/origin/wireos" "$fake/wireos"
make_release() {
    status=0
    "$fake/wireos/scripts/make-world.sh" "$@" >"$fake/output" 2>&1 || status=$?
    echo "$status"
}
checkout_release() {
    status=0
    "$fake/wireos/scripts/checkout-release.sh" "$@" >"$fake/output" 2>&1 || status=$?
    echo "$status"
}
# The commit that each checkout is at: wireos, demo-apps, linux-ports.
heads() {
    for dir in "$fake/wireos" "$fake/wireos/world/apps/demo-apps" "$fake/wireos/world/linux-ports"; do
        git -C "$dir" rev-parse HEAD 2>/dev/null || echo none
    done | tr '\n' ' '
}

expect "make-world.sh --release refuses a version that is no version" "$(make_release --release 1.0)" 2
expect "make-world.sh --release refuses --local" "$(make_release --release 1.0.0 --local)" 2
expect "make-world.sh --release refuses --force" "$(make_release --force --release 1.0.0)" 2
expect "make-world.sh --release needs a version" "$(make_release --release)" 2
expect "checkout-release.sh refuses a release that has no tag" "$(checkout_release 2.0.0)" 1
expect "checkout-release.sh says which tag is missing" "$(cat "$fake/output")" "wireos has no tag v2.0.0"
expect "checkout-release.sh changes nothing without a tag" "$(heads)" "$wireos_b none none "
expect "make-world.sh --release builds with the release's own make-world.sh" \
    "$(make_release --release 1.0.0 --without-ports)" 0
expect "make-world.sh --release passes --without-ports on" \
    "$(grep -c '^the release built with: --without-ports$' "$fake/output")" 1
expect "make-world.sh --release says which release was built" \
    "$(grep -c '^This is the release v1.0.0' "$fake/output")" 1
expect "make-world.sh --release puts every checkout at the release" \
    "$(heads)" "$wireos_a $apps_a $ports_a "

git -C "$fake/wireos" checkout -q main
for name in demo-apps linux-ports wireos; do
    fake_tag "$fake/origin/$name" 1.1.0 main
done
echo change >>"$fake/wireos/world/apps/demo-apps/a"
expect "checkout-release.sh refuses changes that are not committed" "$(checkout_release 1.1.0)" 1
expect "checkout-release.sh says which checkout has changes" \
    "$(cat "$fake/output")" "demo-apps has changes that are not committed: commit or stash them first"
expect "checkout-release.sh keeps changes that are not committed" \
    "$(tail -1 "$fake/wireos/world/apps/demo-apps/a")" change
expect "checkout-release.sh moves no checkout when one has changes" \
    "$(heads)" "$wireos_b $apps_a $ports_a "
git -C "$fake/wireos/world/apps/demo-apps" checkout -q -- a
fake_commit "$fake/wireos/world/apps/demo-apps" lost >/dev/null
expect "checkout-release.sh refuses to leave commits that no branch holds" "$(checkout_release 1.1.0)" 1
git -C "$fake/wireos/world/apps/demo-apps" checkout -q --detach "$apps_a"
fake_tag "$fake/origin/wireos" 1.2.0 main
fake_tag "$fake/origin/demo-apps" 1.2.0 "$apps_a"
fake_tag "$fake/origin/linux-ports" 1.2.0 main
expect "checkout-release.sh refuses a tag that is not what the release's lock names" \
    "$(checkout_release 1.2.0)" 1
expect "checkout-release.sh says which tag differs from the lock" \
    "$(cat "$fake/output")" \
    "demo-apps's tag v1.2.0 is $(echo "$apps_a" | cut -c1-7), but the world.lock of wireos's v1.2.0 names $(echo "$apps_b" | cut -c1-7)"
expect "checkout-release.sh moves from one release to the next" "$(checkout_release 1.1.0)" 0
expect "checkout-release.sh puts every checkout at the release" \
    "$(heads)" "$wireos_b $apps_b $ports_b "
expect "checkout-release.sh leaves the checkouts it moves detached" \
    "$(git -C "$fake/wireos/world/apps/demo-apps" branch --show-current)$(git -C "$fake/wireos/world/linux-ports" branch --show-current)" ""

# The flags of Chromium in scripts/browser.py, with GPU's variable as given.
browser_flags() {
    env WIREOS_BROWSER_GPU="$1" python3 -I -c '
import sys
sys.path.insert(0, "scripts")
import browser
print(" ".join(browser.chromium_flags(["--software"])))' 2>/dev/null
}
expect "the browser draws in software unless asked" "$(browser_flags "")" "--software"
expect "the browser draws in software with WIREOS_BROWSER_GPU=0" "$(browser_flags 0)" "--software"
expect "the browser draws with the GPU with WIREOS_BROWSER_GPU=1" \
    "$(browser_flags 1)" \
    "--enable-unsafe-webgpu --enable-features=Vulkan,VulkanFromANGLE,DefaultANGLEVulkan --use-angle=vulkan --ignore-gpu-blocklist"
expect "a WIREOS_BROWSER_GPU that is neither 0 nor 1 is refused" \
    "$(browser_flags yes || echo "exit $?")" "exit 1"

[ "$failed" = 0 ] || exit 1
echo "The scripts' tests passed."
