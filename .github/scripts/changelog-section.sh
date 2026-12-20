#!/usr/bin/env bash
# Prints the body of one version's section of a changelog (default file:
# CHANGELOG.md): the lines after the heading "## [<version>]" up to the next
# "## " heading, without leading or trailing blank lines. These lines are the
# notes of the GitHub release. The version is compared as a fixed string, so
# 0.1.0 does not match 0.1.0-rc.1 and dots are no wildcards.
# Fails with a message on stderr, and prints nothing to stdout, if the file or
# the section is missing or the section is blank.
set -euo pipefail

if [ $# -lt 1 ] || [ $# -gt 2 ]; then
  echo "Usage: $0 <version> [CHANGELOG.md]" >&2
  exit 2
fi
version=$1
file=${2:-CHANGELOG.md}
if [ ! -f "$file" ]; then
  echo "$0: $file not found" >&2
  exit 1
fi

body=$(awk -v v="$version" '
  BEGIN { heading = "## [" v "]" }
  found && index($0, "## ") == 1 { exit }
  found {
    if ($0 ~ /^[[:space:]]*$/) { blank++; next }
    if (printed) { for (; blank > 0; blank--) print "" }
    blank = 0
    print
    printed = 1
    next
  }
  index($0, heading) == 1 { found = 1; seen = 1 }
  END { if (!seen) exit 3 }
' "$file") || {
  status=$?
  if [ "$status" -eq 3 ]; then
    echo "$0: no section [$version] in $file" >&2
  fi
  exit 1
}

if [ -z "$body" ]; then
  echo "$0: section [$version] in $file is empty" >&2
  exit 1
fi
printf '%s\n' "$body"
