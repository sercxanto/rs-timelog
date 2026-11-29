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

# Trust only the files in this checkout, not configs inherited from other directories.
for config in mise.toml mise.e2e.toml mise.devcontainer.toml rust-toolchain.toml; do
    mise trust "$config"
done

# Cargo's source builds of the developer tools need not live in the app's target volume.
env -u CARGO_TARGET_DIR mise install --locked
mise exec -- rustup target add x86_64-pc-windows-msvc
