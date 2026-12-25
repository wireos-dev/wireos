#!/bin/sh
# Runs every check of this repository: formatting, lints with warnings
# treated as errors, all tests, and known vulnerabilities in the
# dependencies. scripts/check-world.sh runs the other repositories' too.
#
# With VIEWWIRE_DIR set, the checks use the ViewWire there; see
# scripts/viewwire.sh.
set -eu

cd "$(dirname "$0")/.."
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
echo "All checks passed."
