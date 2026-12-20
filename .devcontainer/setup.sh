#!/usr/bin/env bash
set -euo pipefail

# Docker creates empty volumes as root; Dev Containers can also remap vscode's UID.
owner="$(id -u):$(id -g)"
for dir in "$(dirname "$MISE_DATA_DIR")" "$CARGO_TARGET_DIR" "$XWIN_CACHE_DIR" \
    "$HOME/.cache/tauri" app/node_modules; do
    if [ "$(stat -c '%u:%g' "$dir")" != "$owner" ]; then
        sudo chown -R "$owner" "$dir"
    fi
done

# gh is not part of the image; it can come from a feature added outside this repository. Without
# the wrapper every gh command hangs on the keyring, see the comments inside.
if [ -x /usr/bin/gh ]; then
    sudo install -m 0755 .devcontainer/gh-wrapper /usr/local/bin/gh
fi

# Trust only the files in this checkout, not configs inherited from other directories.
for config in mise.toml mise.e2e.toml mise.devcontainer.toml rust-toolchain.toml; do
    mise trust "$config"
done

# Cargo's source builds of the developer tools need not live in the app's target volume.
env -u CARGO_TARGET_DIR mise install --locked
mise exec -- rustup target add x86_64-pc-windows-msvc

# Opt in to project-local agent skills when creating the container.
if [ "${INSTALL_SUPERPOWERS:-0}" = 1 ]; then
    mise run skills:install
    mise run skills:check
fi
