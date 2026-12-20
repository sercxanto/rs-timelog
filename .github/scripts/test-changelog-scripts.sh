#!/usr/bin/env bash
# Tests workspace-version.sh and changelog-section.sh against temporary fixtures.
# Run from anywhere: bash .github/scripts/test-changelog-scripts.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
version_script="$here/workspace-version.sh"
section_script="$here/changelog-section.sh"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

failures=0

pass() { echo "ok   $1"; }
fail() {
  echo "FAIL $1: $2"
  failures=$((failures + 1))
}

# Runs a command, capturing stdout, stderr and the exit status in $out, $err
# and $status.
run() {
  status=0
  "$@" >"$tmp/out" 2>"$tmp/err" || status=$?
  out=$(cat "$tmp/out")
  err=$(cat "$tmp/err")
}

expect_equal() { # name expected actual
  if [ "$2" == "$3" ]; then
    pass "$1"
  else
    fail "$1" "expected [$2] but got [$3]"
  fi
}

expect_status() { # name expected-status
  if [ "$status" -eq "$2" ]; then
    pass "$1 (exit $2)"
  else
    fail "$1" "expected exit $2 but got $status"
  fi
}

expect_failure_without_stdout() { # name
  if [ "$status" -ne 1 ]; then
    fail "$1" "expected exit 1 but got $status"
  elif [ -n "$out" ]; then
    fail "$1" "expected empty stdout but got [$out]"
  elif [ -z "$err" ]; then
    fail "$1" "expected a message on stderr"
  else
    pass "$1 (exit 1, message on stderr)"
  fi
}

test_version_from_workspace_package() {
  cat >"$tmp/Cargo.toml" <<'EOF'
[package]
name = "other"
version = "9.9.9"

[workspace.package]
edition = "2024"
version = "0.1.0-rc.2"
license = "Apache-2.0"

[dependencies]
version = "8.8.8"
EOF
  run bash "$version_script" "$tmp/Cargo.toml"
  expect_equal "version_from_workspace_package" "0.1.0-rc.2" "$out"
  expect_status "version_from_workspace_package" 0

  cat >"$tmp/Cargo.toml" <<'EOF'
[package]
name = "other"
version = "9.9.9"
EOF
  run bash "$version_script" "$tmp/Cargo.toml"
  expect_failure_without_stdout "version_from_workspace_package without table"
}

write_changelog() {
  cat >"$tmp/CHANGELOG.md" <<'EOF'
# Changelog

Intro sentence.

## [0.2.0] - 2026-12-20

### Added

- Two point zero ([#2](https://example.invalid/2))

## [0.1.0] - 2026-12-15

### Added

- One point zero ([#1](https://example.invalid/1))

### Fixed

- A fix for one point zero

## [0.1.0-rc.1] - 2026-12-06

### Added

- Release candidate feature
- Last line of the file
EOF
}

test_section_in_the_middle() {
  write_changelog
  run bash "$section_script" 0.1.0 "$tmp/CHANGELOG.md"
  expected=$'### Added\n\n- One point zero ([#1](https://example.invalid/1))\n\n### Fixed\n\n- A fix for one point zero'
  expect_equal "section_in_the_middle" "$expected" "$out"
  expect_status "section_in_the_middle" 0
}

test_prefix_version_is_exact() {
  write_changelog
  run bash "$section_script" 0.1.0-rc "$tmp/CHANGELOG.md"
  expect_failure_without_stdout "prefix_version_is_exact 0.1.0-rc"
  run bash "$section_script" 0.1 "$tmp/CHANGELOG.md"
  expect_failure_without_stdout "prefix_version_is_exact 0.1"
  run bash "$section_script" 0x1x0 "$tmp/CHANGELOG.md"
  expect_failure_without_stdout "prefix_version_is_exact dots are literal"
  run bash "$section_script" 0.1.0-rc.1 "$tmp/CHANGELOG.md"
  expected=$'### Added\n\n- Release candidate feature\n- Last line of the file'
  expect_equal "prefix_version_is_exact 0.1.0-rc.1" "$expected" "$out"
}

test_last_section_without_final_newline() {
  write_changelog
  printf '%s' "$(cat "$tmp/CHANGELOG.md")" >"$tmp/no-newline.md"
  if [ "$(tail -c1 "$tmp/no-newline.md" | wc -l)" -ne 0 ]; then
    fail "last_section_without_final_newline" "fixture still ends with a newline"
  fi
  run bash "$section_script" 0.1.0-rc.1 "$tmp/no-newline.md"
  expected=$'### Added\n\n- Release candidate feature\n- Last line of the file'
  expect_equal "last_section_without_final_newline" "$expected" "$out"
  # And the same with the final newline present.
  run bash "$section_script" 0.1.0-rc.1 "$tmp/CHANGELOG.md"
  expect_equal "last_section_with_final_newline" "$expected" "$out"
}

test_blank_body_fails() {
  printf '# Changelog\n\n## [1.0.0] - 2026-12-20\n\n\n   \n## [0.9.0] - 2026-12-01\n\n- Something\n' >"$tmp/blank.md"
  run bash "$section_script" 1.0.0 "$tmp/blank.md"
  expect_failure_without_stdout "blank_body_fails"
  printf '# Changelog\n\n## [1.0.0] - 2026-12-20\n' >"$tmp/blank-last.md"
  run bash "$section_script" 1.0.0 "$tmp/blank-last.md"
  expect_failure_without_stdout "blank_body_fails for the last section"
}

test_missing_file_and_usage() {
  run bash "$section_script" 1.0.0 "$tmp/does-not-exist.md"
  expect_failure_without_stdout "missing_file"
  run bash "$section_script"
  expect_status "usage without arguments" 2
  run bash "$version_script" "$tmp/does-not-exist.toml"
  expect_failure_without_stdout "missing Cargo.toml"
}

test_version_from_workspace_package
test_section_in_the_middle
test_prefix_version_is_exact
test_last_section_without_final_newline
test_blank_body_fails
test_missing_file_and_usage

if [ "$failures" -ne 0 ]; then
  echo "$failures check(s) failed" >&2
  exit 1
fi
echo "All checks passed"
