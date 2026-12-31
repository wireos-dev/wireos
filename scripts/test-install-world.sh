#!/bin/sh
# Runs scripts/install-world.sh for real, on a small fake out/, as root
# in a user namespace of its own, with a tmpfs over /opt and fakes of
# the commands that would change the machine: systemctl, useradd,
# getent, bwrap, and date, which names each version. It installs,
# upgrades, and rolls back, keeping the model's key in
# /opt/wireos/etc, and checks the files, their modes, and their
# owners. scripts/test-scripts.sh runs it; where unprivileged user
# namespaces are not allowed, it says so and passes.
set -eu

cd "$(dirname "$0")/.."

if [ "${1:-}" != --in-namespace ]; then
    # Ubuntu's AppArmor may allow the namespace but not a mount in it.
    if ! unshare -rm mount -t tmpfs tmpfs /opt 2>/dev/null; then
        echo "skipped: install-world.sh's real run needs an unprivileged user namespace"
        exit 0
    fi
    exec unshare -rm sh "$0" --in-namespace
fi

mount -t tmpfs tmpfs /opt
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

failed=0
expect() {
    if [ "$2" != "$3" ]; then
        echo "FAILED: $1" >&2
        echo "  expected: $3" >&2
        echo "  got:      $2" >&2
        failed=1
    fi
}

# A checkout with the script, the unit, and an out/ of small files.
tree=$work/tree
mkdir -p "$tree/scripts" "$tree/system" "$tree/out/bin" "$tree/out/web/pkg" \
    "$tree/out/settings" "$tree/out/generator/bin" "$tree/out/images/linux-ports/ghostty"
cp scripts/install-world.sh "$tree/scripts/"
cp system/wireos.service "$tree/system/"
printf '#!/bin/sh\n' >"$tree/out/bin/wireos-server"
chmod 755 "$tree/out/bin/wireos-server"
printf 'bun\n' >"$tree/out/generator/bin/bun"
chmod 755 "$tree/out/generator/bin/bun"
# A setuid and a setgid file, which the installation must not keep.
printf '#!/bin/sh\n' >"$tree/out/bin/setuid"
chmod 4755 "$tree/out/bin/setuid"
printf 'x\n' >"$tree/out/generator/setgid"
chmod 2755 "$tree/out/generator/setgid"
echo v0.9.0 >"$tree/out/version.txt"

# The fakes: systemctl writes what it is asked to a log.
fakes=$work/fakes
mkdir -p "$fakes"
printf '#!/bin/sh\necho "systemctl $*" >>%s/systemctl.log\n' "$work" >"$fakes/systemctl"
printf '#!/bin/sh\necho "useradd $*" >>%s/systemctl.log\n' "$work" >"$fakes/useradd"
printf '#!/bin/sh\nexit 0\n' >"$fakes/getent"
printf '#!/bin/sh\nexit 0\n' >"$fakes/bwrap"
# One second later on each call, so that each version has a name of
# its own and the names sort in the order they were installed.
cat >"$fakes/date" <<EOF
#!/bin/sh
n=\$(cat $work/time 2>/dev/null || echo 10)
echo \$((n + 1)) >$work/time
echo "20270101T0000\${n}Z"
EOF
chmod 755 "$fakes"/*
install_world() {
    PATH="$fakes:$PATH" sh "$tree/scripts/install-world.sh" "$@" 2>"$work/stderr" >"$work/stdout"
}

w=/opt/wireos
key=$w/etc/openrouter.toml

# A first installation.
install_world
v1=20270101T000010Z-v0.9.0
expect "the first installation is current" "$(readlink $w/current)" "versions/$v1"
expect "the key's directory is root's alone" "$(stat -c '%a %U %G' $w/etc)" "700 root root"
expect "the key is made empty, root's, mode 600" "$(stat -c '%a %U %G %s' "$key")" "600 root root 0"
expect "the generator's kit is copied into the version" \
    "$(stat -c '%a' $w/versions/$v1/generator/bin/bun)" 755
expect "the version's files are read-only to others" \
    "$(find $w/versions/$v1 $w/system -perm /022 | wc -l)" 0
expect "no installed file is setuid or setgid" \
    "$(find $w -perm /6000 | wc -l)" 0
expect "the unit loads the key from etc" \
    "$(grep -c '^LoadCredential=openrouter.toml:/opt/wireos/etc/openrouter.toml$' $w/system/wireos.service)" 1
expect "the unit gives the server a cache of its own, mode 700" \
    "$(grep -c '^CacheDirectory=wireos$\|^CacheDirectoryMode=0700$' $w/system/wireos.service)" 2
expect "with no key, the installation says so" \
    "$(grep -c "There is no OpenRouter API key: put one in $key" "$work/stdout")" 1
expect "the service is linked, enabled, and restarted" \
    "$(grep systemctl "$work/systemctl.log" | tr '\n' ';')" \
    "systemctl link /opt/wireos/system/wireos.service;systemctl enable wireos.service;systemctl restart wireos.service;"

# The administrator puts a key there; upgrades never touch it.
echo 'api_key = "sk-or-v1-fake"' >"$key"
install_world
v2=20270101T000011Z-v0.9.0
expect "an upgrade moves the link" "$(readlink $w/current)" "versions/$v2"
expect "an upgrade keeps the key" "$(cat "$key")" 'api_key = "sk-or-v1-fake"'
expect "with a key, the installation says nothing of it" "$(grep -c 'no model' "$work/stdout")" 0
install_world --demo
v3=20270101T000012Z-v0.9.0-demo
expect "a demo keeps the key too" "$(cat "$key")" 'api_key = "sk-or-v1-fake"'
expect "a demo's unit marks it a demo" \
    "$(grep -c '^Environment=WIREOS_DEMO=1$' $w/system/wireos.service)" 1
expect "a demo's unit loads the key" \
    "$(grep -c '^LoadCredential=openrouter.toml:/opt/wireos/etc/openrouter.toml$' $w/system/wireos.service)" 1
install_world
v4=20270101T000013Z-v0.9.0
expect "the last 3 versions are kept" "$(ls $w/versions | tr '\n' ' ')" "$v2 $v3 $v4 "
install_world --rollback
expect "a rollback goes to the version before" "$(readlink $w/current)" "versions/$v3"
expect "a rollback puts back its unit" \
    "$(grep -c '^Environment=WIREOS_DEMO=1$' $w/system/wireos.service)" 1
install_world --rollback "$v2"
expect "a rollback by name goes to that version" "$(readlink $w/current)" "versions/$v2"
expect "a rollback keeps the key" "$(cat "$key")" 'api_key = "sk-or-v1-fake"'

# Without out/generator, a version is installed without it.
mv "$tree/out/generator" "$work/generator"
install_world
v5=20270101T000014Z-v0.9.0
expect "without the kit, the installation says so" \
    "$(cat "$work/stderr")" "out/generator is not there: this version generates no app"
expect "without the kit, the version has none" "$(ls $w/versions/$v5 | tr '\n' ' ')" \
    "bin images settings web wireos.service "
mv "$work/generator" "$tree/out/generator"

# A key's directory that is not root's alone is made so again.
chmod 755 $w/etc
install_world
expect "the key's directory is made root's alone again" "$(stat -c '%a' $w/etc)" 700

[ "$failed" = 0 ] || exit 1
echo "install-world.sh's real run passed."
