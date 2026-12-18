# shellcheck shell=bash
# Shared by the PR check and the version bump, so both read notes the same way.
#
# Notes are the bullets of the last "Release Notes:" section. A wrapped bullet is
# joined into one line. The first paragraph that is not a bullet ends the section;
# only Co-authored-by and Signed-off-by trailers may follow it.

# Prints the entries, one per line.
release_notes_entries() {
  _release_notes_scan entries
}

# Prints one line per formatting problem that could hide an entry, such as a
# nested bullet or text after the section.
release_notes_problems() {
  _release_notes_scan problems
}

_release_notes_scan() {
  awk -v want="$1" '
    function trailer(line) { return tolower(line) ~ /^(co-authored-by|signed-off-by):/ || line ~ /^-{3,}$/ }
    { sub(/\r$/, "") }
    tolower($0) ~ /^release notes:[[:space:]]*$/ { inside = 1; done = 0; out = ""; probs = ""; cur = ""; gap = 0; next }
    !inside { next }
    /^[[:space:]]*$/ { if (cur != "") gap = 1; next }
    done { if (!trailer($0)) probs = probs "text after the release notes: " $0 "\n"; next }
    /^- / { if (cur != "") out = out cur "\n"; cur = $0; gap = 0; next }
    /^[[:space:]]*[-*+][[:space:]]/ { probs = probs "nested or non-dash bullet: " $0 "\n"; next }
    {
      if (cur == "" || gap) {
        if (cur != "") out = out cur "\n"
        cur = ""
        done = 1
        if (!trailer($0)) probs = probs "text after the release notes: " $0 "\n"
        next
      }
      sub(/^[[:space:]]+/, "")
      cur = cur " " $0
    }
    END {
      if (cur != "") out = out cur "\n"
      printf "%s", (want == "entries" ? out : probs)
    }
  '
}

# Prints the kind of one entry: na, breaking, output or note. Prefixes match in
# any case and may be bold, so "- **Breaking:** ..." counts.
release_notes_kind() {
  local text
  text=$(printf '%s' "${1#-}" | tr '[:upper:]' '[:lower:]')
  text=${text#"${text%%[![:space:]]*}"}
  text=${text#\*\*}
  case $text in
    n/a | n/a[!a-z0-9]*) echo na ;;
    breaking:* | breaking\*\*:*) echo breaking ;;
    output:* | output\*\*:*) echo output ;;
    *) echo note ;;
  esac
}

# Prints the newest stable release tag (vX.Y.Z, no pre-release suffix).
# If a ref is given, only tags merged into it are considered. An optional second
# argument names a tag to skip, such as the candidate's own tag on a retry.
latest_release_tag() {
  local ref=${1:-}
  local exclude=${2:-}
  local tags tag
  if [[ -n "$ref" ]]; then
    tags=$(git tag --merged "$ref" --list 'v[0-9]*' --sort=-v:refname)
  else
    tags=$(git tag --list 'v[0-9]*' --sort=-v:refname)
  fi
  while IFS= read -r tag; do
    if [[ -n "$tag" && "$tag" != *-* && "$tag" != "$exclude" ]]; then
      printf '%s\n' "$tag"
      return 0
    fi
  done <<< "$tags"
}

# Collects release notes from commits in <range> into RN_* arrays.
collect_release_notes() {
  local range=$1
  local repo_url=$2
  local log_file record subject pr problems entries entry kind line text has_real_note
  RN_BREAKING=()
  RN_OUTPUT=()
  RN_OTHER=()
  RN_SKIPPED=()
  RN_MALFORMED=()
  RN_PR_NUMBERS=()

  log_file=$(mktemp)
  if ! git log --reverse --format='%s%n%b%x1e' "$range" > "$log_file"; then
    rm -f "$log_file"
    return 1
  fi

  while IFS= read -r -d $'\x1e' record; do
    record=${record#$'\n'}
    [[ -n "$record" ]] || continue
    subject=${record%%$'\n'*}
    pr=$(sed -n 's/.*(#\([0-9][0-9]*\))$/\1/p' <<< "$subject")
    has_real_note=false

    problems=$(release_notes_problems <<< "$record")
    if [[ -n "$problems" ]]; then
      RN_MALFORMED+=("$subject: ${problems//$'\n'/; }")
      # A Breaking: or Output: line hidden by bad formatting still sets the minimum bump.
      while IFS= read -r line; do
        text=${line#*: }
        text=${text#"${text%%[![:space:]]*}"}
        text=${text#[-*+]}
        case $(release_notes_kind "-$text") in
          breaking)
            RN_BREAKING+=("-$text")
            has_real_note=true
            ;;
          output)
            RN_OUTPUT+=("-$text")
            has_real_note=true
            ;;
        esac
      done <<< "$problems"
    fi

    entries=$(release_notes_entries <<< "$record")
    if [[ -z "$entries" ]]; then
      RN_SKIPPED+=("no notes: $subject")
    else
      while IFS= read -r entry; do
        kind=$(release_notes_kind "$entry")
        if [[ $kind == na ]]; then
          RN_SKIPPED+=("N/A: $subject")
          continue
        fi
        has_real_note=true
        [[ -n "$pr" ]] && entry="$entry ([#$pr]($repo_url/pull/$pr))"
        case $kind in
          breaking) RN_BREAKING+=("$entry") ;;
          output) RN_OUTPUT+=("$entry") ;;
          *) RN_OTHER+=("$entry") ;;
        esac
      done <<< "$entries"
    fi

    if $has_real_note && [[ -n "$pr" ]]; then
      RN_PR_NUMBERS+=("$pr")
    fi
  done < "$log_file"
  rm -f "$log_file"
}

# Verifies that <next> satisfies the minimum version bump required since <last_tag>.
check_bump_level() {
  local last_tag=$1
  local next=$2
  local breaking_count=$3
  local output_count=$4
  local candidate=${5:-}
  [[ -n "$last_tag" ]] || return 0

  local base=${last_tag#v}
  local bmajor bminor _ nmajor nminor kind msrv_then msrv_now
  IFS=. read -r bmajor bminor _ <<< "$base"
  IFS=. read -r nmajor nminor _ <<< "$next"
  if [[ $(printf '%s\n' "$base" "$next" | sort -V | tail -n1) != "$next" || "$next" == "$base" ]]; then
    printf 'v%s is not newer than %s\n' "$next" "$last_tag" >&2
    return 1
  fi
  if [[ $nmajor == "$bmajor" && $nminor == "$bminor" ]]; then
    kind="patch"
  elif [[ $nmajor == "$bmajor" ]]; then
    kind="minor"
  else
    kind="major"
  fi
  if ((breaking_count > 0)) && [[ $kind == patch || ($kind == minor && $bmajor -ge 1) ]]; then
    printf 'Breaking notes since %s need a %s release\n' "$last_tag" "$([[ $bmajor -ge 1 ]] && echo major || echo minor)" >&2
    return 1
  fi
  if ((output_count > 0)) && [[ $kind == patch ]]; then
    printf 'Output notes since %s need at least a minor release\n' "$last_tag" >&2
    return 1
  fi
  msrv_then=$(git show "$last_tag:Cargo.toml" | manifest_value rust-version)
  if [[ -n "$candidate" ]]; then
    msrv_now=$(git show "$candidate:Cargo.toml" | manifest_value rust-version)
  else
    msrv_now=$(manifest_value rust-version < Cargo.toml)
  fi
  if [[ $kind == patch && "$msrv_then" != "$msrv_now" &&
    $(printf '%s\n' "$msrv_then" "$msrv_now" | sort -V | tail -n1) == "$msrv_now" ]]; then
    printf 'rust-version rose since %s (%s -> %s); that needs at least a minor release\n' "$last_tag" "$msrv_then" "$msrv_now" >&2
    return 1
  fi
}

# Succeeds when CHANGELOG.md has an exact "## <version>" heading.
changelog_has_version() {
  local version=$1
  local file=${2:-CHANGELOG.md}
  [[ -f "$file" ]] || return 1
  awk -v ver="$version" '
    { sub(/\r$/, "") }
    $1 == "##" && $2 == ver { found = 1; exit }
    END { exit !found }
  ' "$file"
}

# Prints the trimmed body under "## <version>" up to the next "## " heading.
changelog_section() {
  local version=$1
  local file=${2:-CHANGELOG.md}
  [[ -f "$file" ]] || return 0
  awk -v ver="$version" '
    { sub(/\r$/, "") }
    $1 == "##" && $2 == ver { inside = 1; next }
    inside && /^##[[:space:]]/ { exit }
    inside { lines[++n] = $0 }
    END {
      start = 1
      while (start <= n && lines[start] ~ /^[[:space:]]*$/) start++
      end = n
      while (end >= start && lines[end] ~ /^[[:space:]]*$/) end--
      for (i = start; i <= end; i++) print lines[i]
    }
  ' "$file"
}

# Fails if any PR number with a real release note is missing its /pull/N) link.
check_changelog_prs() {
  local section=$1
  shift
  local missing=() pr
  for pr in "$@"; do
    if ! grep -Fq "/pull/${pr})" <<< "$section"; then
      missing+=("#$pr")
    fi
  done
  if ((${#missing[@]} > 0)); then
    printf 'CHANGELOG section is missing release notes for PRs: %s\n' "${missing[*]}" >&2
    return 1
  fi
}
