#!/usr/bin/env bash
# Rewrites the Version field of a .deb built by Tauri so that a SemVer
# pre-release sorts before its release in dpkg: 0.1.0-rc.1 becomes 0.1.0~rc.1.
# In Debian versions a hyphen starts the package revision, so dpkg would order
# 0.1.0-rc.1 after 0.1.0. Tauri already does this for RPM, not for .deb.
# The file name stays unchanged. A version without a hyphen is left alone.
set -euo pipefail

if [ $# -ne 1 ]; then
  echo "Usage: $0 <package.deb>" >&2
  exit 2
fi
package=$(realpath "$1")
version=$(dpkg-deb -f "$package" Version)
case "$version" in
  *-*) ;;
  *)
    echo "Version $version has no pre-release suffix; $package is unchanged."
    exit 0
    ;;
esac
release=${version%%-*}
debian=${version/-/\~}
if ! dpkg --compare-versions "$debian" lt "$release"; then
  echo "$debian does not sort before $release." >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
# Keep the compression of the original data and control members.
compression=$(ar t "$package" | sed -n 's/^data\.tar\.\{0,1\}//p')
case "$compression" in
  gz) compression=gzip ;;
  xz | zst) ;;
  '') compression=none ;;
  *) echo "Unknown data compression in $package: $compression" >&2; exit 1 ;;
esac

dpkg-deb --raw-extract "$package" "$work/root"
sed -i "s/^Version: .*/Version: $debian/" "$work/root/DEBIAN/control"
dpkg-deb --root-owner-group -Z"$compression" --build "$work/root" "$work/new.deb" >/dev/null

# Only the version may differ: same control fields otherwise, same files.
# The listings differ in form only: dpkg-deb writes ./ prefixes, the root
# directory and owner names where Tauri writes ids.
listing() {
  dpkg-deb --contents "$1" |
    awk '{ owner = $2; sub(/^root\/root$/, "0/0", owner); path = $6
           sub(/^\.\//, "", path); sub(/\/$/, "", path)
           if (path != "" && path != ".") print $1, owner, $3, path }' |
    sort -k4
}
diff <(listing "$package") <(listing "$work/new.deb")
diff <(dpkg-deb -f "$package" | grep -v '^Version:') <(dpkg-deb -f "$work/new.deb" | grep -v '^Version:')
test "$(dpkg-deb -f "$work/new.deb" Version)" = "$debian"

mv -- "$work/new.deb" "$package"
echo "Set the Debian version of $package to $debian."
