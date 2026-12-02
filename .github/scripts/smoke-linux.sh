#!/usr/bin/env bash
# Run only on a disposable runner with the .deb installed and a fixed AppImage path.
set -euo pipefail

mode=$1
package=$(realpath "$2")
case "$mode" in
  deb|appimage-rollover) desktop=Openbox ;;
  appimage|appimage-first-start) desktop=XFCE ;;
  *) echo "Unknown Linux package test: $mode" >&2; exit 2 ;;
esac
profile=$(mktemp -d)
config="$profile/config"
data="$profile/data"
runtime="$profile/runtime"
cleanup() {
  local status=$?
  # The document portal can leave its FUSE mount behind when the private bus exits.
  if mountpoint -q -- "$runtime/doc"; then
    if ! fusermount3 -uz -- "$runtime/doc" && mountpoint -q -- "$runtime/doc"; then
      echo "Could not detach the document portal mount at $runtime/doc." >&2
      exit "$((status == 0 ? 1 : status))"
    fi
  fi
  # Xfconf can flush settings after the private D-Bus session stops.
  local cleanup_error delay
  for delay in 0 0.25 0.25 0.5 1; do
    sleep "$delay"
    if cleanup_error=$(rm -rf --one-file-system -- "$profile" 2>&1); then
      exit "$status"
    fi
  done
  printf '%s\n' "$cleanup_error" >&2
  exit "$((status == 0 ? 1 : status))"
}
trap cleanup EXIT
mkdir -p "$config" "$data" "$runtime"
gtimelog_env=(-u GTIMELOG_HOME)
if [ "$mode" != appimage-first-start ]; then
  mkdir -p "$profile/log"
  gtimelog_env=("GTIMELOG_HOME=$profile/log")
fi
chmod 700 "$runtime"

echo "Linux package smoke: $(uname -m), $(. /etc/os-release && echo "$PRETTY_NAME"), $desktop/X11."
env -u DBUS_SESSION_BUS_ADDRESS -u WAYLAND_DISPLAY -u SESSION_MANAGER -u DESKTOP_SESSION \
  -u GSETTINGS_SCHEMA_DIR -u GSETTINGS_BACKEND \
  "${gtimelog_env[@]}" HOME="$profile" XDG_CONFIG_HOME="$config" XDG_DATA_HOME="$data" XDG_RUNTIME_DIR="$runtime" \
  XDG_CACHE_HOME="$profile/cache" XDG_CURRENT_DESKTOP="$desktop" \
  ICEAUTHORITY="$profile/.ICEauthority" XDG_SESSION_TYPE=x11 LC_ALL=C.UTF-8 GDK_BACKEND=x11 \
  dbus-run-session -- xvfb-run -a -s '-screen 0 1280x800x24' \
  /usr/bin/python3 "$(dirname "$0")/smoke-linux.py" "$mode" "$package"
