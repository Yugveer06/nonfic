#!/usr/bin/env bash
# Builds the Wasm crate and runs the matching wasm-bindgen CLI over it.
# Usage: bash scripts/build-wasm.sh <nodejs|web> <output-dir>
#
# The build goes to ./target whatever CARGO_TARGET_DIR says, because the CLI
# cache lives there too, and the old output is removed first so a failed step
# cannot leave a stale binary behind to be tested or packaged.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:?usage: build-wasm.sh <nodejs|web> <output-dir>}
out_dir=${2:?usage: build-wasm.sh <nodejs|web> <output-dir>}
locked=${CI:+--locked}

source scripts/lib/wasm-bindgen.sh
rm -rf "$out_dir" target/wasm32-unknown-unknown/release/nonfic_wasm.wasm
cargo build -p nonfic-wasm --lib --release --target wasm32-unknown-unknown --target-dir target $locked
cli=$(wasm_bindgen_cli)
"$cli" --target "$target" --out-dir "$out_dir" target/wasm32-unknown-unknown/release/nonfic_wasm.wasm
