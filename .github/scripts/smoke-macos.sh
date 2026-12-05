#!/usr/bin/env bash
set -euo pipefail

dmg=$1
zip=$2
workspace=$(mktemp -d)
mount="$workspace/mount"
attached=false
app_pid=
cleanup() {
  if [ -n "$app_pid" ]; then
    kill "$app_pid" 2>/dev/null || true
    wait "$app_pid" 2>/dev/null || true
  fi
  if $attached; then hdiutil detach "$mount"; fi
  rm -rf -- "$workspace"
}
trap cleanup EXIT

mkdir -p "$mount" "$workspace/dmg" "$workspace/zip"
hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dmg"
attached=true
ditto "$mount/rs-timelog.app" "$workspace/dmg/rs-timelog.app"
hdiutil detach "$mount"
attached=false
ditto -x -k "$zip" "$workspace/zip"

for type in dmg zip; do
  app="$workspace/$type/rs-timelog.app"
  binary="$app/Contents/MacOS/rs-timelog"
  echo "$type architectures: $(lipo -archs "$binary")"
  lipo "$binary" -verify_arch x86_64 arm64
  codesign --verify --deep --strict --verbose=2 "$app"
  codesign -dv "$app" 2>&1 | grep -Fx 'Signature=adhoc'
done

swiftc "$(dirname "$0")/visible-window.swift" -o "$workspace/visible-window"
session_status=0
"$workspace/visible-window" session || session_status=$?
if [ "$session_status" -eq 2 ]; then
  echo '::warning::No graphical login session on the macOS runner. DMG and ZIP window launches remain open.'
  exit 0
fi
test "$session_status" -eq 0

menu_status=0
"$workspace/visible-window" menu-access || menu_status=$?
case "$menu_status" in
  0) ;;
  2) echo '::warning::The macOS runner does not allow Accessibility and keyboard automation. Native menu checks remain open.' ;;
  *) exit "$menu_status" ;;
esac

for type in dmg zip; do
  language=en
  if [ "$type" = zip ]; then language=de; fi
  profile="$workspace/$type/profile"
  mkdir -p "$profile/log" "$profile/Library/Application Support/io.github.sercxanto.rs-timelog"
  log="$profile/log/timelog.txt"
  date '+%Y-%m-%d %H:%M: Synthetic package check' > "$log"
  printf "log-file = '%s'\nlanguage = '%s'\n" "$log" "$language" \
    > "$profile/Library/Application Support/io.github.sercxanto.rs-timelog/settings.toml"
  HOME="$profile" GTIMELOG_HOME="$profile/log" \
    "$workspace/$type/rs-timelog.app/Contents/MacOS/rs-timelog" > "$profile/app.log" 2>&1 &
  app_pid=$!
  visible=false
  for ((attempt = 0; attempt < 120; attempt++)); do
    if ! kill -0 "$app_pid" 2>/dev/null; then break; fi
    if "$workspace/visible-window" "$app_pid"; then
      visible=true
      break
    fi
    sleep 0.25
  done
  if ! $visible; then
    cat "$profile/app.log" >&2
    echo "::error::$type did not display its main window while its process was running."
    exit 1
  fi
  echo "$type opened a visible main window on $(uname -m) (PID $app_pid)."
  if [ "$menu_status" -eq 0 ]; then
    "$workspace/visible-window" "$app_pid" "$language"
    if wait "$app_pid"; then
      echo "$type passed native menu and shortcut checks in $language."
    else
      app_status=$?
      app_pid=
      cat "$profile/app.log" >&2
      echo "::error::$type exited with status $app_status after Cmd+Q."
      exit "$app_status"
    fi
  else
    kill "$app_pid"
    wait "$app_pid" 2>/dev/null || true
  fi
  app_pid=
done
