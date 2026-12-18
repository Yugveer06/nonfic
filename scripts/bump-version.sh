#!/usr/bin/env bash
# Prepares a release PR: bumps the workspace and npm package versions, drafts
# the CHANGELOG section from the release notes merged since the last release,
# and opens the PR. Merging the PR publishes the release.
#
# Usage: bash scripts/bump-version.sh <patch|minor|major|X.Y.Z> [--local]
#   X.Y.Z    an explicit version, needed for the first release
#   --local  don't sync with origin, push or open the PR
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/lib/manifest.sh
source scripts/lib/release-notes.sh

branch=""
die() {
  printf 'error: %s\n' "$*" >&2
  [[ -z "$branch" ]] || printf 'To undo: git switch -f main && git branch -D %s\n' "$branch" >&2
  exit 1
}

level=${1:-}
local_only=false
case ${2:-} in
  "") ;;
  --local) local_only=true ;;
  *) die "unknown option '$2'" ;;
esac
(($# <= 2)) || die "too many arguments"
[[ -n "$level" ]] || die "usage: $0 <patch|minor|major|X.Y.Z> [--local]"

[[ -z $(git status --porcelain --untracked-files=no) ]] || die "commit or stash your changes first"
[[ $(git branch --show-current) == main ]] || die "run this on main"
$local_only || git pull --quiet --ff-only --tags origin main

versions=$(manifest_value version < Cargo.toml)
[[ $(wc -l <<< "$versions") == 1 && -n "$versions" ]] || die "expected one version line in Cargo.toml"
current=$versions
repo_url=$(manifest_value repository < Cargo.toml)

last_tag=$(latest_release_tag)
if [[ -n "$last_tag" ]]; then
  git merge-base --is-ancestor "$last_tag" HEAD || die "$last_tag is not in the history of main"
fi
base=${last_tag#v}

if [[ "$level" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  next=$level
else
  [[ -n "$base" ]] || die "nothing is released yet; give the first version, e.g. $current"
  IFS=. read -r major minor patch <<< "$base"
  case $level in
    patch) next="$major.$minor.$((patch + 1))" ;;
    minor) next="$major.$((minor + 1)).0" ;;
    major) next="$((major + 1)).0.0" ;;
    *) die "unknown level '$level'" ;;
  esac
fi
[[ -z $(git tag --list "v$next") ]] || die "v$next is already tagged"
if changelog_has_version "$next" CHANGELOG.md; then
  die "CHANGELOG.md already has a section for $next"
fi

collect_release_notes "${last_tag:+$last_tag..}HEAD" "$repo_url"

if [[ -n "$base" ]]; then
  check_bump_level "$last_tag" "$next" "${#RN_BREAKING[@]}" "${#RN_OUTPUT[@]}" || exit 1
  command -v cargo-semver-checks > /dev/null ||
    die "install cargo-semver-checks first: cargo install --locked cargo-semver-checks"
fi

branch=release/v$next
git switch --quiet -c "$branch"
trap 'printf "Stopped on %s. To undo: git switch -f main && git branch -D %s\n" "$branch" "$branch" >&2' ERR
if [[ "$next" != "$current" ]]; then
  sed "s/^\(version[[:space:]]*=[[:space:]]*\)\"$current\"/\1\"$next\"/" Cargo.toml > Cargo.toml.new
  mv Cargo.toml.new Cargo.toml
  cargo update --workspace --quiet
fi

node - "$next" << 'NODE'
const fs = require("node:fs");
const next = process.argv[2];

const pkgPath = "packages/nonfic/package.json";
const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
if (pkg.version !== next) {
  pkg.version = next;
  fs.writeFileSync(pkgPath, `${JSON.stringify(pkg, null, 2)}\n`);
}

const lockPath = "packages/nonfic/package-lock.json";
const lock = JSON.parse(fs.readFileSync(lockPath, "utf8"));
let lockChanged = false;
if (lock.version !== next) {
  lock.version = next;
  lockChanged = true;
}
if (lock.packages && lock.packages[""] && lock.packages[""].version !== next) {
  lock.packages[""].version = next;
  lockChanged = true;
}
if (lockChanged) {
  fs.writeFileSync(lockPath, `${JSON.stringify(lock, null, 2)}\n`);
}
NODE

# Compare the API with the last release. Without --release-type the checker reads
# the bump from the versions, so 0.1.0 -> 0.2.0 may break the API, as Cargo allows.
# The second run, as a minor release, finds breaks that no Breaking: note admits.
if [[ -n "$last_tag" ]]; then
  cargo semver-checks check-release -p nonfic --baseline-rev "$last_tag"
  if ((${#RN_BREAKING[@]} == 0)) &&
    ! cargo semver-checks check-release -p nonfic --baseline-rev "$last_tag" --release-type minor > /dev/null 2>&1; then
    die "cargo semver-checks found a breaking API change, but no release note since $last_tag starts with Breaking:"
  fi
fi

notes=("${RN_BREAKING[@]}" "${RN_OUTPUT[@]}" "${RN_OTHER[@]}")
((${#notes[@]})) || notes=("- No user-facing changes.")
[[ -f CHANGELOG.md ]] || printf '# Changelog\n' > CHANGELOG.md
{
  head -n1 CHANGELOG.md
  printf '\n## %s - %s\n\n' "$next" "$(date -u +%Y-%m-%d)"
  printf '%s\n' "${notes[@]}"
  tail -n +2 CHANGELOG.md
} > CHANGELOG.md.new
mv CHANGELOG.md.new CHANGELOG.md

bash scripts/check.sh

git add Cargo.toml Cargo.lock packages/nonfic/package.json packages/nonfic/package-lock.json CHANGELOG.md
git commit --quiet --file - << MSG
Release v$next

Release Notes:

- N/A
MSG
bash scripts/verify-release.sh
trap - ERR

printf '\nPrepared v%s on branch %s.\n' "$next" "$branch"
if ((${#RN_MALFORMED[@]})); then
  printf 'These commits have malformed release notes. Check by hand that nothing Breaking or Output was missed:\n'
  printf '  %s\n' "${RN_MALFORMED[@]}"
fi
if ((${#RN_SKIPPED[@]})); then
  printf 'Left out of the changelog, check these are right:\n'
  printf '  %s\n' "${RN_SKIPPED[@]}"
fi

if $local_only; then
  printf 'To undo: git switch main && git branch -D %s\n' "$branch"
  exit 0
fi
git push --quiet -u origin "$branch"
gh pr create --base main --head "$branch" --title "Release v$next" --body "Merging this publishes v$next to crates.io and npm. Edit CHANGELOG.md here before merging.

Release Notes:

- N/A"
