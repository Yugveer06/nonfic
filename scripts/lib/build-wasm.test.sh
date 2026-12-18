#!/usr/bin/env bash
# Tests for scripts/build-wasm.sh. Run by scripts/check.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
touch "$dir/keep-me.txt"

if bash scripts/build-wasm.sh bogus "$dir" >/dev/null 2>&1; then
  echo "FAIL build-wasm.sh accepted invalid target" >&2
  exit 1
fi

if [[ ! -f "$dir/keep-me.txt" ]]; then
  echo "FAIL build-wasm.sh removed unrelated file in output dir" >&2
  exit 1
fi

echo "build-wasm: all tests passed"
