# shellcheck shell=bash
# Prints the path of the wasm-bindgen CLI that matches the `wasm-bindgen` crate
# in Cargo.lock, downloading the prebuilt release into target/ on first use.
# The CLI and the crate must have the same version, so the lockfile is the
# only place the version is written down.
#
# Call it as `cli=$(wasm_bindgen_cli)` on its own line. `set -e` does not reach
# into a command substitution used inside another command, so every step here
# returns on failure itself.
wasm_bindgen_cli() {
  local version
  version=$(awk '/^name = "wasm-bindgen"$/ { found = 1; next } found && /^version = / { print $3; exit }' Cargo.lock | tr -d '"')
  if [ -z "$version" ]; then
    echo "wasm-bindgen not found in Cargo.lock" >&2
    return 1
  fi

  local triple exe=""
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) triple=x86_64-unknown-linux-musl ;;
    Linux-aarch64) triple=aarch64-unknown-linux-musl ;;
    Darwin-arm64) triple=aarch64-apple-darwin ;;
    Darwin-x86_64) triple=x86_64-apple-darwin ;;
    MINGW*-x86_64 | MSYS*-x86_64) triple=x86_64-pc-windows-msvc exe=.exe ;;
    *)
      echo "no prebuilt wasm-bindgen for $(uname -s)-$(uname -m)" >&2
      return 1
      ;;
  esac

  local dir="target/wasm-bindgen-cli/$version"
  local name="wasm-bindgen-$version-$triple"
  local cli="$dir/$name/wasm-bindgen$exe"
  if [ ! -x "$cli" ]; then
    local url="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version"
    local sha256
    if command -v sha256sum >/dev/null; then
      sha256="sha256sum -c -"
    else
      sha256="shasum -a 256 -c -"
    fi
    rm -rf "$dir"
    mkdir -p "$dir" || return 1
    curl -fsSL "$url/$name.tar.gz" -o "$dir/$name.tar.gz" >&2 || return 1
    curl -fsSL "$url/$name.tar.gz.sha256sum" -o "$dir/$name.sha256sum" >&2 || return 1
    # The published checksum names a file in the maintainers' layout.
    awk -v file="$name.tar.gz" '{ print $1 "  " file }' "$dir/$name.sha256sum" >"$dir/$name.check" || return 1
    (cd "$dir" && $sha256 <"$name.check" >&2 && tar -xzf "$name.tar.gz") || return 1
  fi
  echo "$cli"
}
