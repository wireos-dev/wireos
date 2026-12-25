#!/bin/sh
# Builds the whole system from source into world/: the server, the
# launcher, every app in the launcher's registry, and ViewWire's web
# display. The revisions of the other repositories are the ones world.lock
# names, and every app is built with that one revision of ViewWire,
# whatever its own repository asks for.
#
#   scripts/make-world.sh           fetch every repository at its revision
#   scripts/make-world.sh --local   use ../viewwire, ../builtin-apps, and
#                                   ../demo-apps as they are, to try
#                                   changes that are not pushed yet; the
#                                   server and the launcher are then built
#                                   with ../viewwire too
#
# Then run it with:
#
#   world/bin/wireos-server --web-dir world/web
#
# Building the web display needs the wasm32-unknown-unknown target and a
# matching wasm-bindgen CLI; see ViewWire's README.
set -eu

cd "$(dirname "$0")/.."
root=$PWD
local=false
case "${1:-}" in
    "") ;;
    --local) local=true ;;
    *) echo "usage: $0 [--local]" >&2; exit 2 ;;
esac

viewwire_repository=https://github.com/wireos-dev/viewwire

# One target directory for every repository, so that what they share,
# ViewWire above all, is compiled once.
export CARGO_TARGET_DIR="$root/target"
mkdir -p world/bin world/src/apps

# Prints the revision world.lock names for repository $1.
locked() {
    revision=$(sed -n "s|^$1 \([0-9a-f]\{40\}\)\$|\1|p" "$root/world.lock")
    if [ -z "$revision" ]; then
        echo "world.lock names no revision of $1" >&2
        return 1
    fi
    echo "$revision"
}

# Prints the directory holding repository $1, which is checked out in
# directory $2 at the revision world.lock names unless the checkout next
# to this repository is used.
source_of() {
    name=$(basename "$1" .git)
    if $local; then
        (cd "$root/../$name" && pwd)
        return
    fi
    revision=$(locked "$1")
    dir="$2/$name"
    if [ ! -d "$dir/.git" ]; then
        git clone --quiet "$1" "$dir" >&2
    fi
    if ! git -C "$dir" cat-file -e "$revision^{commit}" 2>/dev/null; then
        git -C "$dir" fetch --quiet origin >&2
    fi
    # Forced, since a build below may have changed Cargo.lock there.
    git -C "$dir" checkout --quiet --force --detach "$revision" >&2
    echo "$dir"
}

# Builds the packages named, in the workspace of the current directory,
# with the configuration file $1 if it is not empty.
build() {
    config=$1
    shift
    if [ -z "$config" ]; then
        cargo build "$@"
        return
    fi
    # Replacing ViewWire changes Cargo.lock, which is not this script's to
    # change: put it back afterwards.
    cp Cargo.lock "$root/world/Cargo.lock.saved"
    status=0
    cargo build --config "$config" "$@" || status=$?
    cp "$root/world/Cargo.lock.saved" Cargo.lock
    rm "$root/world/Cargo.lock.saved"
    return $status
}

# Puts the built program $1 in world/bin. A program that is running cannot
# be written over, but it can be replaced.
put() {
    cp "target/debug/$1" "world/bin/$1.new"
    mv "world/bin/$1.new" "world/bin/$1"
}

viewwire=$(source_of "$viewwire_repository" "$root/world/src")

# Tells Cargo to take ViewWire's crates from that directory wherever a
# workspace asks for them from ViewWire's repository. Cargo reads this
# file by itself for every workspace under world/src/apps, which
# scripts/check-apps.sh relies on; for the others it is named below.
mkdir -p world/src/apps/.cargo
viewwire_config="$root/world/src/apps/.cargo/config.toml"
{
    echo "[patch.\"$viewwire_repository\"]"
    for crate in viewwire-sdk viewwire-display viewwire-protocol; do
        echo "$crate = { path = \"$viewwire/crates/$crate\" }"
    done
} > "$viewwire_config"

echo "==> server and launcher"
if $local; then
    build "$viewwire_config" -p wireos-server -p wireos-launcher
else
    # Cargo.toml pins the revision world.lock names, which
    # scripts/check.sh verifies.
    build "" --locked -p wireos-server -p wireos-launcher
fi
put wireos-server
put wireos-launcher

: > world/apps.txt
world/bin/wireos-launcher --list-apps | while read -r program repository; do
    dir=$(source_of "$repository" "$root/world/src/apps")
    revision=$(git -C "$dir" rev-parse HEAD)
    echo "==> $program ($repository at $revision)"
    (cd "$dir" && build "$viewwire_config" -p "$program")
    put "$program"
    echo "$program $repository $revision" >> world/apps.txt
done

echo "==> web display (ViewWire at $(git -C "$viewwire" rev-parse HEAD))"
# Its script finds the build in its own target directory.
(cd "$viewwire" && env -u CARGO_TARGET_DIR ./scripts/build-web.sh)
ln -sfn "$viewwire/web" world/web

echo "The world is in $root/world. Run it with:"
echo "  world/bin/wireos-server --web-dir world/web"
