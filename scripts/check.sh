#!/bin/sh
# Runs every check of this repository: formatting, lints with warnings
# treated as errors, all tests, and known vulnerabilities in the
# dependencies. scripts/check-world.sh runs the other repositories' too.
#
# With VIEWWIRE_DIR set, the checks use the ViewWire there; see
# scripts/viewwire.sh. What is written in TypeScript is checked with that
# ViewWire too, or else with the one in world/viewwire, since no package
# pins one; see scripts/typescript.sh.
set -eu

cd "$(dirname "$0")/.."
echo "==> files in the index"
scripts/check-tracked.sh
. scripts/viewwire.sh

echo "==> rustfmt"
cargo fmt --all --check
echo "==> clippy"
cargo clippy --workspace --all-targets -- -D warnings
echo "==> tests"
cargo test --workspace
echo "==> cargo-deny"
if command -v cargo-deny >/dev/null; then
    cargo deny check advisories sources
elif [ -n "${CI:-}" ]; then
    echo "cargo-deny is not installed" >&2
    exit 1
else
    echo "skipped: install it with cargo install --locked cargo-deny"
fi
echo "==> scripts"
scripts/test-scripts.sh
echo "==> TypeScript"
. scripts/tools.sh
. scripts/typescript.sh
check_typescript
echo "All checks passed."
