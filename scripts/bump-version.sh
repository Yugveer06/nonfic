#!/usr/bin/env bash
# Prepares a release PR: bumps the workspace version, drafts the CHANGELOG section
# from the release notes merged since the last release, and opens the PR. Merging
# the PR publishes the release.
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

# The newest stable release tag. Pre-release tags such as v0.2.0-rc.1 don't count.
tags=$(git tag --list 'v[0-9]*' --sort=-v:refname)
last_tag=""
while IFS= read -r tag; do
  if [[ -n "$tag" && $tag != *-* ]]; then
    last_tag=$tag
    break
  fi
done <<< "$tags"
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

log_file=$(mktemp)
trap 'rm -f "$log_file"' EXIT
git log --reverse --format='%s%n%b%x1e' "${last_tag:+$last_tag..}HEAD" > "$log_file"

breaking=() output=() other=() skipped=() malformed=()
while IFS= read -r -d $'\x1e' record; do
  record=${record#$'\n'}
  [[ -n "$record" ]] || continue
  subject=${record%%$'\n'*}
  pr=$(sed -n 's/.*(#\([0-9][0-9]*\))$/\1/p' <<< "$subject")
  problems=$(release_notes_problems <<< "$record")
  if [[ -n "$problems" ]]; then
    malformed+=("$subject: ${problems//$'\n'/; }")
    # A Breaking: or Output: line hidden by bad formatting still sets the minimum bump.
    while IFS= read -r line; do
      text=${line#*: }
      text=${text#"${text%%[![:space:]]*}"}
      text=${text#[-*+]}
      case $(release_notes_kind "-$text") in
        breaking) breaking+=("-$text") ;;
        output) output+=("-$text") ;;
      esac
    done <<< "$problems"
  fi
  entries=$(release_notes_entries <<< "$record")
  if [[ -z "$entries" ]]; then
    skipped+=("no notes: $subject")
    continue
  fi
  while IFS= read -r entry; do
    kind=$(release_notes_kind "$entry")
    if [[ $kind == na ]]; then
      skipped+=("N/A: $subject")
      continue
    fi
    [[ -n "$pr" ]] && entry="$entry ([#$pr]($repo_url/pull/$pr))"
    case $kind in
      breaking) breaking+=("$entry") ;;
      output) output+=("$entry") ;;
      *) other+=("$entry") ;;
    esac
  done <<< "$entries"
done < "$log_file"

if [[ -n "$base" ]]; then
  IFS=. read -r bmajor bminor _ <<< "$base"
  IFS=. read -r nmajor nminor _ <<< "$next"
  [[ $(printf '%s\n' "$base" "$next" | sort -V | tail -n1) == "$next" && "$next" != "$base" ]] ||
    die "v$next is not newer than $last_tag"
  if [[ $nmajor == "$bmajor" && $nminor == "$bminor" ]]; then
    kind="patch"
  elif [[ $nmajor == "$bmajor" ]]; then
    kind="minor"
  else
    kind="major"
  fi
  if ((${#breaking[@]})) && [[ $kind == patch || ($kind == minor && $bmajor -ge 1) ]]; then
    die "Breaking notes since $last_tag need a $([[ $bmajor -ge 1 ]] && echo major || echo minor) release"
  fi
  if ((${#output[@]})) && [[ $kind == patch ]]; then
    die "Output notes since $last_tag need at least a minor release"
  fi
  msrv_then=$(git show "$last_tag:Cargo.toml" | manifest_value rust-version)
  msrv_now=$(manifest_value rust-version < Cargo.toml)
  if [[ $kind == patch && "$msrv_then" != "$msrv_now" &&
    $(printf '%s\n' "$msrv_then" "$msrv_now" | sort -V | tail -n1) == "$msrv_now" ]]; then
    die "rust-version rose since $last_tag ($msrv_then -> $msrv_now); that needs at least a minor release"
  fi
  command -v cargo-semver-checks > /dev/null ||
    die "install cargo-semver-checks first: cargo install --locked cargo-semver-checks"
fi

branch=release/v$next
git switch --quiet -c "$branch"
trap 'rm -f "$log_file"; printf "Stopped on %s. To undo: git switch -f main && git branch -D %s\n" "$branch" "$branch" >&2' ERR
if [[ "$next" != "$current" ]]; then
  sed "s/^\(version[[:space:]]*=[[:space:]]*\)\"$current\"/\1\"$next\"/" Cargo.toml > Cargo.toml.new
  mv Cargo.toml.new Cargo.toml
  cargo update --workspace --quiet
fi

# Compare the API with the last release. Without --release-type the checker reads
# the bump from the versions, so 0.1.0 -> 0.2.0 may break the API, as Cargo allows.
# The second run, as a minor release, finds breaks that no Breaking: note admits.
if [[ -n "$last_tag" ]]; then
  cargo semver-checks check-release -p nonfic --baseline-rev "$last_tag"
  if ((${#breaking[@]} == 0)) &&
    ! cargo semver-checks check-release -p nonfic --baseline-rev "$last_tag" --release-type minor > /dev/null 2>&1; then
    die "cargo semver-checks found a breaking API change, but no release note since $last_tag starts with Breaking:"
  fi
fi

notes=("${breaking[@]}" "${output[@]}" "${other[@]}")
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

git add Cargo.toml Cargo.lock CHANGELOG.md
git commit --quiet --file - << MSG
Release v$next

Release Notes:

- N/A
MSG
trap 'rm -f "$log_file"' ERR

printf '\nPrepared v%s on branch %s.\n' "$next" "$branch"
if ((${#malformed[@]})); then
  printf 'These commits have malformed release notes. Check by hand that nothing Breaking or Output was missed:\n'
  printf '  %s\n' "${malformed[@]}"
fi
if ((${#skipped[@]})); then
  printf 'Left out of the changelog, check these are right:\n'
  printf '  %s\n' "${skipped[@]}"
fi

if $local_only; then
  printf 'To undo: git switch main && git branch -D %s\n' "$branch"
  exit 0
fi
git push --quiet -u origin "$branch"
gh pr create --base main --head "$branch" --title "Release v$next" --body "Merging this publishes v$next to crates.io and npm. Edit CHANGELOG.md here before merging.

Release Notes:

- N/A"
