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

# The Wasm build is tested on the exact binary JavaScript would load. Neither
# tool is optional, so a missing one fails instead of skipping. The build goes
# to ./target whatever CARGO_TARGET_DIR says, because the paths below, the CLI
# cache and the Node tests all read from there, and the old output is removed
# so a failed step cannot leave a stale binary to test.
command -v node >/dev/null || { echo "node is required to test nonfic-wasm" >&2; exit 1; }
source scripts/lib/wasm-bindgen.sh
rm -rf target/nonfic-wasm-node target/wasm32-unknown-unknown/release/nonfic_wasm.wasm
run cargo build -p nonfic-wasm --lib --release --target wasm32-unknown-unknown --target-dir target $locked
cli=$(wasm_bindgen_cli)
run "$cli" --target nodejs --out-dir target/nonfic-wasm-node \
  target/wasm32-unknown-unknown/release/nonfic_wasm.wasm
run node --test crates/nonfic-wasm/tests/parity.test.mjs

if ! rustup run "$msrv" rustc --version >/dev/null 2>&1; then
  run rustup toolchain install "$msrv" --profile minimal --no-self-update
fi
run cargo "+$msrv" check -p nonfic --lib $locked
