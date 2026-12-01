#!/usr/bin/env bash
# Run only on a disposable runner with the .deb installed and a fixed AppImage path.
set -euo pipefail

mode=$1
package=$(realpath "$2")
profile=$(mktemp -d)
trap 'rm -rf -- "$profile"' EXIT
config="$profile/config"
data="$profile/data"
runtime="$profile/runtime"
mkdir -p "$config" "$data" "$runtime" "$profile/log"
chmod 700 "$runtime"

echo "Linux package smoke: $(uname -m), $(. /etc/os-release && echo "$PRETTY_NAME"), Openbox/X11."
env -u DBUS_SESSION_BUS_ADDRESS -u WAYLAND_DISPLAY -u GSETTINGS_SCHEMA_DIR -u GSETTINGS_BACKEND \
  HOME="$profile" XDG_CONFIG_HOME="$config" XDG_DATA_HOME="$data" XDG_RUNTIME_DIR="$runtime" \
  GTIMELOG_HOME="$profile/log" XDG_CURRENT_DESKTOP=Openbox LC_ALL=C.UTF-8 GDK_BACKEND=x11 \
  dbus-run-session -- xvfb-run -a -s '-screen 0 1280x800x24' \
  /usr/bin/python3 "$(dirname "$0")/smoke-linux.py" "$mode" "$package"
