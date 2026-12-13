#!/usr/bin/env bash
# Runs every CI check in CI's order. CI runs this script too, so a clean local
# run predicts a green CI run. Usage: bash scripts/check.sh
set -euo pipefail
cd "$(dirname "$0")/.."

source scripts/lib/manifest.sh
msrv=$(manifest_value rust-version < Cargo.toml)
: "${msrv:?rust-version not found in Cargo.toml}"
# CI must use the committed lockfile; locally, Cargo may update it.
locked=${CI:+--locked}
export RUSTDOCFLAGS="-D warnings"

run() {
  printf '\n+ %s\n' "$*"
  "$@"
}

run bash scripts/lib/release-notes.test.sh
run cargo fmt --all --check
run cargo clippy --workspace --all-targets $locked -- -D warnings
run cargo test --workspace $locked
run cargo doc --workspace --no-deps $locked
run cargo check -p nonfic --lib --target wasm32-unknown-unknown $locked

if ! rustup run "$msrv" rustc --version >/dev/null 2>&1; then
  run rustup toolchain install "$msrv" --profile minimal --no-self-update
fi
run cargo "+$msrv" check -p nonfic --lib $locked
