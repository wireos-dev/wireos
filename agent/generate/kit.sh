#!/bin/sh
# Builds the generator's kit into directory $1 (WireOS's design decision
# 35, docs/generative-apps.md): what an app that a model writes is
# type-checked and bundled with, in a sandbox without a network, and
# what it runs on. Called by scripts/make-world.sh with the root of the
# repository as the current directory, Bun on PATH, and VIEWWIRE_DIR
# set, after the TypeScript packages were linked.
#
#   bin/bun            the pinned Bun, which bundles and runs the app
#   bin/tsc, bin/*.d.ts  the native TypeScript compiler and its libraries
#   node_modules/      viewwire and wireos, as their sources, and the
#                      declarations they need; nothing else can be
#                      imported, and nothing is installed
#   tsconfig.json, package.json, src/, out/
#
# The kit is read-only to the build, which sees only it, the sources in
# src, and the directory out that it writes the bundle to.
set -eu

kit=$1
viewwire=${VIEWWIRE_DIR:?}
rm -rf "$kit"
mkdir -p "$kit/bin" "$kit/node_modules/@types" "$kit/node_modules/@bufbuild" "$kit/src" "$kit/out"

cp "$(command -v bun)" "$kit/bin/bun"
# The compiler and the declarations come from the packages the agent and
# ts check with, which scripts/check.sh installs but make-world.sh does
# not: installed here exactly as bun.lock names them, without running
# any package's install script, so that a fresh checkout, as CI's, has
# them.
for package in agent ts; do
    (cd "$package" && bun install --frozen-lockfile --ignore-scripts --silent)
done
tsc_dir=agent/node_modules/@typescript/typescript-$(uname -s | tr 'A-Z' 'a-z')-$(uname -m | sed 's/x86_64/x64/;s/aarch64/arm64/')/lib
cp "$tsc_dir"/tsc "$tsc_dir"/*.d.ts "$kit/bin/"

# A package is its package.json and its sources, as Bun and the compiler
# resolve it: no tests, no scripts, and no links out of the kit.
mkdir -p "$kit/node_modules/viewwire" "$kit/node_modules/wireos"
cp "$viewwire/ts/package.json" "$kit/node_modules/viewwire/"
cp -R "$viewwire/ts/src" "$viewwire/ts/gen" "$kit/node_modules/viewwire/"
cp ts/package.json "$kit/node_modules/wireos/"
cp -R ts/src "$kit/node_modules/wireos/"
cp -RL "$viewwire/ts/node_modules/@bufbuild/protobuf" "$kit/node_modules/@bufbuild/"
cp -RL ts/node_modules/@types/bun ts/node_modules/@types/node "$kit/node_modules/@types/"
cp -RL ts/node_modules/bun-types ts/node_modules/undici-types "$kit/node_modules/"

cp agent/generate/tsconfig.json "$kit/tsconfig.json"
echo '{"type":"module"}' > "$kit/package.json"

# Nothing in the kit asks for a privilege: a setuid or setgid file here
# would be bound into every build and every generated app. The sandbox
# sets no_new_privs and mounts nosuid, so the bit could give nothing,
# but a kit that has one was not built as this script builds it.
setuid=$(find "$kit" -perm /6000)
if [ -n "$setuid" ]; then
    echo "kit.sh: the kit holds setuid or setgid files:" >&2
    echo "$setuid" >&2
    exit 1
fi
