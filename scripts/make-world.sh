#!/bin/sh
# Builds the whole system from source into world/: the server, the
# launcher, every app in the launcher's registry at the revision the
# registry names, and ViewWire's web display at the revision Cargo.toml
# pins.
#
#   scripts/make-world.sh           fetch every repository at its revision
#   scripts/make-world.sh --local   use ../viewwire, ../builtin-apps, and
#                                   ../demo-apps as they are, to try
#                                   changes that are not pushed yet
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

# One target directory for every repository, so that what they share,
# ViewWire above all, is compiled once.
export CARGO_TARGET_DIR="$root/target"
mkdir -p world/bin world/src

# Prints the directory holding repository $1 at revision $2.
source_of() {
    name=$(basename "$1" .git)
    if $local; then
        echo "$root/../$name"
        return
    fi
    dir="$root/world/src/$name"
    if [ ! -d "$dir/.git" ]; then
        git clone --quiet "$1" "$dir" >&2
    fi
    if ! git -C "$dir" cat-file -e "$2^{commit}" 2>/dev/null; then
        git -C "$dir" fetch --quiet origin >&2
    fi
    git -C "$dir" checkout --quiet --detach "$2" >&2
    echo "$dir"
}

echo "==> server and launcher"
cargo build -p wireos-server -p wireos-launcher
cp target/debug/wireos-server target/debug/wireos-launcher world/bin/

world/bin/wireos-launcher --list-apps > world/apps.txt
while read -r program repository revision; do
    echo "==> $program ($repository at $revision)"
    dir=$(source_of "$repository" "$revision")
    (cd "$dir" && cargo build --locked -p "$program")
    cp "target/debug/$program" world/bin/
done < world/apps.txt

revision=$(sed -n 's/^viewwire-sdk = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)
test -n "$revision"
echo "==> web display (viewwire at $revision)"
dir=$(source_of https://github.com/wireos-dev/viewwire "$revision")
# Its script finds the build in its own target directory.
(cd "$dir" && env -u CARGO_TARGET_DIR ./scripts/build-web.sh)
ln -sfn "$dir/web" world/web

echo "The world is in $root/world. Run it with:"
echo "  world/bin/wireos-server --web-dir world/web"
