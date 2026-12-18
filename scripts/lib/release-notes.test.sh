#!/usr/bin/env bash
# Tests for release-notes.sh and check-release-notes.sh. Run by scripts/check.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
source scripts/lib/release-notes.sh

failures=0
expect_entries() {
  local name=$1 body=$2 want=$3 got
  got=$(printf '%b' "$body" | release_notes_entries)
  if [[ "$got" != "$want" ]]; then
    printf 'FAIL %s\n  want: %q\n  got:  %q\n' "$name" "$want" "$got"
    failures=$((failures + 1))
  fi
}
expect_check() {
  local name=$1 body=$2 want=$3 got=pass
  printf '%b' "$body" | bash scripts/check-release-notes.sh > /dev/null 2>&1 || got=fail
  if [[ "$got" != "$want" ]]; then
    printf 'FAIL check %s: want %s, got %s\n' "$name" "$want" "$got"
    failures=$((failures + 1))
  fi
}

expect_entries "wrapped bullet and trailer" \
  'Summary\n\nRelease Notes:\n\n- Fixed a thing\n  across two lines\n- Breaking: removed X\n\nCo-authored-by: A <a@example.com>\n' \
  $'- Fixed a thing across two lines\n- Breaking: removed X'
expect_entries "last heading wins" \
  'See the Release Notes:\nRelease Notes:\n\n- old\n\nRelease Notes:\n\n- new\n' '- new'
expect_entries "CRLF" 'Release Notes:\r\n\r\n- Fixed CRLF\r\n' '- Fixed CRLF'
expect_entries "blank lines between bullets" 'Release Notes:\n\n- one\n\n- two\n' $'- one\n- two'
expect_entries "heading without bullets" 'Release Notes:\n\nTODO\n- not a note\n' ''
expect_entries "no heading" 'Just a summary\n- a list item\n' ''

expect_kind() {
  local got
  got=$(release_notes_kind "$1")
  if [[ "$got" != "$2" ]]; then
    printf 'FAIL kind of %q: want %s, got %s\n' "$1" "$2" "$got"
    failures=$((failures + 1))
  fi
}
expect_kind "- N/A" na
expect_kind "- n/a (tests only)" na
expect_kind "- Nailed it" note
expect_kind "- Breaking: Renamed X." breaking
expect_kind "- breaking: renamed x" breaking
expect_kind "- **Breaking:** Renamed X." breaking
expect_kind "- **Breaking**: Renamed X." breaking
expect_kind "- Output: Fill favors area." output
expect_kind "- **output:** fill favors area" output
expect_kind "- Fixed a breaking bug" note

expect_check "empty body" '' fail
expect_check "template placeholder" "$(cat .github/pull_request_template.md)" fail
expect_check "N/A" 'Summary\n\nRelease Notes:\n\n- N/A\n' pass
expect_check "real note" 'Release Notes:\n\n- Fixed overflow counting.\n' pass
expect_check "empty bullet" 'Release Notes:\n\n- \n' fail
expect_check "nested Output under a note" 'Release Notes:\n\n- Fixed a crash.\n  - Output: fill changed.\n' fail
expect_check "Breaking after a paragraph" 'Release Notes:\n\n- Fixed a crash.\n\nAlso:\n\n- Breaking: renamed X\n' fail
expect_check "star bullet" 'Release Notes:\n\n- Fixed a crash.\n* Breaking: renamed X\n' fail
expect_check "N/A with another note" 'Release Notes:\n\n- N/A\n- Output: fill changed.\n' fail
expect_check "co-author trailer after notes" 'Release Notes:\n\n- Fixed a crash.\n\nCo-authored-by: A <a@example.com>\n' pass
expect_check "github squash divider before co-author" 'Release Notes:\n\n- Fixed a crash.\n\n---------\n\nCo-authored-by: A <a@example.com>\n' pass
expect_check "placeholder without N/A" 'Release Notes:\n\n- Added/Fixed/Improved/Changed ...\n' fail

# Changelog section parsing and exact /pull/N) link matching.
changelog_sample=$'# Changelog\n\n## 0.1.0-rc.1 - 2026-12-17\n\n- RC note ([#99](https://example.com/r/pull/99))\n\n## 0.1.0 - 2026-12-18\n\n- First note ([#123](https://example.com/r/pull/123))\n\n## 0.0.9 - 2026-12-01\n\n- Older note\n'
changelog_file=$(mktemp)
scratch=""
cleanup() {
  rm -f "$changelog_file"
  [[ -z "$scratch" ]] || rm -rf "$scratch"
}
trap cleanup EXIT
printf '%s' "$changelog_sample" > "$changelog_file"

if ! changelog_has_version "0.1.0" "$changelog_file"; then
  printf 'FAIL changelog_has_version 0.1.0\n'
  failures=$((failures + 1))
fi
if changelog_has_version "0.1.00" "$changelog_file"; then
  printf 'FAIL changelog_has_version matched 0.1.00\n'
  failures=$((failures + 1))
fi
got_section=$(changelog_section "0.1.0" "$changelog_file")
if [[ "$got_section" != '- First note ([#123](https://example.com/r/pull/123))' ]]; then
  printf 'FAIL changelog_section 0.1.0: got %q\n' "$got_section"
  failures=$((failures + 1))
fi
if check_changelog_prs "$got_section" 12 > /dev/null 2>&1; then
  printf 'FAIL check_changelog_prs matched /pull/12) inside /pull/123)\n'
  failures=$((failures + 1))
fi
if ! check_changelog_prs "$got_section" 123 > /dev/null 2>&1; then
  printf 'FAIL check_changelog_prs missed /pull/123)\n'
  failures=$((failures + 1))
fi

# Scratch-repo scenario for collect_release_notes, check_bump_level and verify-release.sh.
repo_root=$PWD
scratch=$(mktemp -d)
(
  cd "$scratch"
  git init --quiet -b main
  git config user.name "Test"
  git config user.email "test@example.com"
  mkdir -p packages/nonfic

  write_manifests() {
    local ver=$1 msrv=$2 pkg_ver=${3:-$1}
    cat > Cargo.toml << EOF
[workspace.package]
version = "$ver"
rust-version = "$msrv"
repository = "https://github.com/example/nonfic"
EOF
    cat > packages/nonfic/package.json << EOF
{
  "name": "nonfic",
  "version": "$pkg_ver"
}
EOF
    cat > packages/nonfic/package-lock.json << EOF
{
  "name": "nonfic",
  "version": "$pkg_ver",
  "packages": {
    "": {
      "name": "nonfic",
      "version": "$pkg_ver"
    }
  }
}
EOF
  }

  write_manifests 0.1.0 1.85
  printf '# Changelog\n\n## 0.1.0 - 2026-12-18\n\n- Initial release.\n' > CHANGELOG.md
  git add -A
  git commit --quiet -m "Initial release"
  git tag v0.1.0

  # Add PRs since v0.1.0: an Output change (#12), a Breaking change (#123), and an N/A PR (#124).
  printf 'a\n' > change1.txt
  git add change1.txt
  git commit --quiet -m $'sampler: Change fill (#12)\n\nRelease Notes:\n\n- Output: Changed fill.'

  printf 'b\n' > change2.txt
  git add change2.txt
  git commit --quiet -m $'sampler: Break API (#123)\n\nRelease Notes:\n\n- Breaking: Renamed X.'

  printf 'c\n' > change3.txt
  git add change3.txt
  git commit --quiet -m $'docs: Fix typo (#124)\n\nRelease Notes:\n\n- N/A'

  # Patch bump 0.1.1 must fail because of Output/Breaking notes.
  write_manifests 0.1.1 1.85
  cat > CHANGELOG.md << 'EOF'
# Changelog

## 0.1.1 - 2026-12-19

- Breaking: Renamed X. ([#123](https://github.com/example/nonfic/pull/123))
- Output: Changed fill. ([#12](https://github.com/example/nonfic/pull/12))

## 0.1.0 - 2026-12-18

- Initial release.
EOF
  git add -A
  git commit --quiet -m $'Release v0.1.1\n\nRelease Notes:\n\n- N/A'
  ! bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null 2>&1

  # Minor bump 0.2.0 missing /pull/12) must fail even though /pull/123) is present.
  write_manifests 0.2.0 1.85
  cat > CHANGELOG.md << 'EOF'
# Changelog

## 0.2.0 - 2026-12-19

- Breaking: Renamed X. ([#123](https://github.com/example/nonfic/pull/123))

## 0.1.0 - 2026-12-18

- Initial release.
EOF
  git add -A
  git commit --quiet -m $'Release v0.2.0 (missing PR 12)\n\nRelease Notes:\n\n- N/A'
  ! bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null 2>&1

  # Package version mismatch must fail.
  write_manifests 0.2.0 1.85 0.1.0
  cat > CHANGELOG.md << 'EOF'
# Changelog

## 0.2.0 - 2026-12-19

- Breaking: Renamed X. ([#123](https://github.com/example/nonfic/pull/123))
- Output: Changed fill. ([#12](https://github.com/example/nonfic/pull/12))

## 0.1.0 - 2026-12-18

- Initial release.
EOF
  git add -A
  git commit --quiet -m $'Release v0.2.0 (mismatched npm version)\n\nRelease Notes:\n\n- N/A'
  ! bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null 2>&1

  # Complete 0.2.0 with matching versions and both PR links must pass.
  write_manifests 0.2.0 1.85
  git add -A
  git commit --quiet -m $'Release v0.2.0\n\nRelease Notes:\n\n- N/A'
  bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null

  # Retrying on the exact same commit after v0.2.0 is tagged must still pass.
  git tag v0.2.0
  bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null

  # Tagging v0.2.0 on a different commit must fail.
  git commit --quiet --allow-empty -m $'Later commit\n\nRelease Notes:\n\n- N/A'
  ! bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null 2>&1

  # Raised MSRV on a patch release 0.2.1 must fail.
  write_manifests 0.2.1 1.86
  cat > CHANGELOG.md << 'EOF'
# Changelog

## 0.2.1 - 2026-12-20

- No user-facing changes.

## 0.2.0 - 2026-12-19

- Breaking: Renamed X. ([#123](https://github.com/example/nonfic/pull/123))
- Output: Changed fill. ([#12](https://github.com/example/nonfic/pull/12))
EOF
  git add -A
  git commit --quiet -m $'Release v0.2.1\n\nRelease Notes:\n\n- N/A'
  ! bash "$repo_root/scripts/verify-release.sh" "$scratch" > /dev/null 2>&1
) || {
  printf 'FAIL scratch-repo release verification scenario\n'
  failures=$((failures + 1))
}

((failures == 0)) || exit 1
echo "release notes: all tests passed"
