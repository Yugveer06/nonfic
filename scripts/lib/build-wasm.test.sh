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

mkdir -p "$dir/snippets/other-tool" "$dir/snippets/nonfic-wasm-0000000000000000"
touch "$dir/nonfic_wasm_notes.txt" "$dir/snippets/other-tool/keep.js" "$dir/snippets/nonfic-wasm-0000000000000000/old.js"

if ! out=$(bash scripts/build-wasm.sh web "$dir" 2>&1); then
  printf '%s\n' "$out" >&2
  echo "FAIL build-wasm.sh failed on valid target" >&2
  exit 1
fi

for keep in "$dir/nonfic_wasm_notes.txt" "$dir/snippets/other-tool/keep.js"; do
  if [[ ! -f "$keep" ]]; then
    echo "FAIL build-wasm.sh removed unrelated file: $keep" >&2
    exit 1
  fi
done

if [[ -e "$dir/snippets/nonfic-wasm-0000000000000000" ]]; then
  echo "FAIL build-wasm.sh kept stale owned snippet directory" >&2
  exit 1
fi

for generated in "$dir/nonfic_wasm.js" "$dir/nonfic_wasm_bg.wasm"; do
  if [[ ! -f "$generated" ]]; then
    echo "FAIL build-wasm.sh did not create $generated" >&2
    exit 1
  fi
done

echo "build-wasm: all tests passed"
