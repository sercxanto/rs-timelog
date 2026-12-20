#!/usr/bin/env bash
# Prints the version from the [workspace.package] table of a Cargo.toml
# (default: Cargo.toml in the current directory), for example 0.1.0-rc.2.
# Fails with a message on stderr if the file or the version is missing.
set -euo pipefail

if [ $# -gt 1 ]; then
  echo "Usage: $0 [Cargo.toml]" >&2
  exit 2
fi
file=${1:-Cargo.toml}
if [ ! -f "$file" ]; then
  echo "$0: $file not found" >&2
  exit 1
fi

version=$(awk '
  /^[[:space:]]*\[/ { in_table = ($0 ~ /^[[:space:]]*\[workspace\.package\][[:space:]]*(#.*)?$/); next }
  in_table && /^[[:space:]]*version[[:space:]]*=/ {
    line = $0
    sub(/^[^=]*=[[:space:]]*"/, "", line)
    sub(/".*$/, "", line)
    print line
    exit
  }
' "$file")

if [ -z "$version" ]; then
  echo "$0: no version in [workspace.package] of $file" >&2
  exit 1
fi
printf '%s\n' "$version"
