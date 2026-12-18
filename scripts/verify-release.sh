#!/usr/bin/env bash
# Verifies that the checked-out commit is a valid release candidate:
# - workspace Cargo.toml, packages/nonfic/package.json and its lockfile agree
# - CHANGELOG.md has a non-empty section for the version
# - if v<version> is already tagged, it points to HEAD
# - bump level satisfies Breaking/Output/MSRV rules since the previous tag
# - every PR with a real release note since the previous tag appears in the
#   version's CHANGELOG section as /pull/N)
#
# Usage: bash scripts/verify-release.sh [repo-dir]
set -euo pipefail
script_dir=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$script_dir/..}"

# shellcheck source=scripts/lib/manifest.sh
source "$script_dir/lib/manifest.sh"
# shellcheck source=scripts/lib/release-notes.sh
source "$script_dir/lib/release-notes.sh"

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

versions=$(manifest_value version < Cargo.toml)
[[ $(wc -l <<< "$versions") == 1 && -n "$versions" ]] || die "expected one version line in Cargo.toml"
version=$versions
repo_url=$(manifest_value repository < Cargo.toml)

node - "$version" << 'NODE'
const fs = require("node:fs");
const expected = process.argv[2];

const pkg = JSON.parse(fs.readFileSync("packages/nonfic/package.json", "utf8"));
if (pkg.version !== expected) {
  console.error(`packages/nonfic/package.json version ${pkg.version} differs from Cargo.toml ${expected}`);
  process.exit(1);
}

const lock = JSON.parse(fs.readFileSync("packages/nonfic/package-lock.json", "utf8"));
if (lock.version !== expected || (lock.packages && lock.packages[""] && lock.packages[""].version !== expected)) {
  console.error(`packages/nonfic/package-lock.json version differs from Cargo.toml ${expected}`);
  process.exit(1);
}
NODE

changelog_has_version "$version" CHANGELOG.md || die "CHANGELOG.md has no section for $version"
section=$(changelog_section "$version" CHANGELOG.md)
[[ -n "$section" ]] || die "CHANGELOG.md section for $version is empty"

head_sha=$(git rev-parse HEAD)
if git rev-parse --verify --quiet "refs/tags/v$version" > /dev/null; then
  tag_sha=$(git rev-parse "refs/tags/v$version^{commit}")
  [[ "$tag_sha" == "$head_sha" ]] || die "v$version already tags $tag_sha, not $head_sha"
fi

last_tag=$(latest_release_tag HEAD "v$version")
collect_release_notes "${last_tag:+$last_tag..}HEAD" "$repo_url"
check_bump_level "$last_tag" "$version" "${#RN_BREAKING[@]}" "${#RN_OUTPUT[@]}" HEAD
if ((${#RN_PR_NUMBERS[@]} > 0)); then
  check_changelog_prs "$section" "${RN_PR_NUMBERS[@]}"
fi

printf 'Verified release v%s at %s (since %s, %d PR(s) with notes).\n' \
  "$version" "${head_sha:0:7}" "${last_tag:-beginning}" "${#RN_PR_NUMBERS[@]}"
