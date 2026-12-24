#!/bin/sh
# Runs every check: formatting, lints with warnings treated as errors, all
# tests, and known vulnerabilities in the dependencies.
set -eu

cd "$(dirname "$0")/.."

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
