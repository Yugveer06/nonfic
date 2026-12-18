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
    function trailer(line) { return tolower(line) ~ /^(co-authored-by|signed-off-by):/ }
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
