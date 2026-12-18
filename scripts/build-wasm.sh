#!/usr/bin/env bash
# Builds the Wasm crate and runs the matching wasm-bindgen CLI over it.
# Usage: bash scripts/build-wasm.sh <nodejs|web> <output-dir>
#
# The build goes to ./target whatever CARGO_TARGET_DIR says, because the CLI
# cache lives there too. Previous build outputs in <output-dir> are removed
# first so a failed step cannot leave a stale binary behind.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:-}
out_dir=${2:-}
if [[ $# -ne 2 || ( "$target" != "nodejs" && "$target" != "web" ) || -z "$out_dir" ]]; then
  echo "usage: build-wasm.sh <nodejs|web> <output-dir>" >&2
  exit 2
fi
locked=()
[[ -n ${CI:-} ]] && locked=(--locked)

source scripts/lib/wasm-bindgen.sh
rm -rf \
  "$out_dir/nonfic_wasm.js" \
  "$out_dir/nonfic_wasm.d.ts" \
  "$out_dir/nonfic_wasm_bg.wasm" \
  "$out_dir/nonfic_wasm_bg.wasm.d.ts" \
  "$out_dir"/snippets/nonfic-wasm-* \
  target/wasm32-unknown-unknown/release/nonfic_wasm.wasm
cargo build -p nonfic-wasm --lib --release --target wasm32-unknown-unknown --target-dir target "${locked[@]}"
cli=$(wasm_bindgen_cli)
"$cli" --target "$target" --out-dir "$out_dir" target/wasm32-unknown-unknown/release/nonfic_wasm.wasm
