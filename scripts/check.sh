#!/usr/bin/env bash
# Runs every CI check in CI's order. CI runs this script too, so a clean local
# run predicts a green CI run. Usage: bash scripts/check.sh
set -euo pipefail
cd "$(dirname "$0")/.."

source scripts/lib/manifest.sh
msrv=$(manifest_value rust-version < Cargo.toml)
: "${msrv:?rust-version not found in Cargo.toml}"
# CI must use the committed lockfile; locally, Cargo may update it.
locked=()
[[ -n ${CI:-} ]] && locked=(--locked)
export RUSTDOCFLAGS="-D warnings"

run() {
  printf '\n+ %s\n' "$*"
  "$@"
}

command -v shellcheck >/dev/null || { echo "shellcheck is required to lint shell scripts" >&2; exit 1; }
run shellcheck --version
run shellcheck scripts/*.sh scripts/lib/*.sh

run bash scripts/lib/release-notes.test.sh
run bash scripts/lib/build-wasm.test.sh
run cargo fmt --all --check
run cargo clippy --workspace --all-targets "${locked[@]}" -- -D warnings
run cargo test --workspace "${locked[@]}"
run cargo doc --workspace --no-deps "${locked[@]}"
run cargo check -p nonfic --lib --target wasm32-unknown-unknown "${locked[@]}"

# The Wasm build and the npm package are tested on the exact binaries they
# ship. None of the tools is optional, so a missing one fails instead of
# skipping. Both builds delete their old output first.
command -v node >/dev/null || { echo "node is required to test nonfic-wasm" >&2; exit 1; }
run node --version
run bash scripts/build-wasm.sh nodejs target/nonfic-wasm-node
run node --test crates/nonfic-wasm/tests/parity.test.mjs

package_version=$(node -p "require('./packages/nonfic/package.json').version")
[ "$package_version" = "$(manifest_value version < Cargo.toml)" ] || {
  echo "packages/nonfic/package.json version $package_version differs from Cargo.toml" >&2
  exit 1
}
run bash scripts/build-wasm.sh web packages/nonfic/src/wasm
run npm ci --ignore-scripts --no-audit --no-fund --prefix packages/nonfic
run packages/nonfic/node_modules/.bin/biome ci .
run npm run build --prefix packages/nonfic
run npm run typecheck --prefix packages/nonfic
run npm test --prefix packages/nonfic

if ! rustup run "$msrv" rustc --version >/dev/null 2>&1; then
  run rustup toolchain install "$msrv" --profile minimal --no-self-update
fi
run cargo "+$msrv" check -p nonfic --lib "${locked[@]}"
