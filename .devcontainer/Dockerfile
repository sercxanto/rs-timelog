# Dev container for rs-timelog: Rust + Tauri 2, Linux native, Windows x86_64 by cross build.
# Debian Bookworm keeps the glibc requirement of locally built Linux packages low.

# Tauri's installer script needs Win\RestartManager.nsh, which Bookworm's NSIS 3.08 lacks.
FROM debian:trixie-slim AS nsis-headers
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends nsis-common

FROM mcr.microsoft.com/devcontainers/rust:2.1-bookworm

ARG TAURI_CLI_VERSION=2.12.6
ARG CARGO_XWIN_VERSION=0.24.2
ARG TAURI_DRIVER_VERSION=2.2.0
ARG LLVM_VERSION=19

RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        # Tauri 2: https://v2.tauri.app/start/prerequisites/
        build-essential \
        curl \
        file \
        libayatana-appindicator3-dev \
        librsvg2-dev \
        libssl-dev \
        libwebkit2gtk-4.1-dev \
        libxdo-dev \
        wget \
        # End-to-end tests: https://v2.tauri.app/develop/tests/webdriver/
        webkit2gtk-driver \
        # AppImage packaging
        patchelf \
        xdg-utils \
        # Windows cross build: https://v2.tauri.app/distribute/windows-installer/
        # A newer LLVM from Bookworm, the default package (14) is too old for the Windows SDK.
        clang-${LLVM_VERSION} \
        lld-${LLVM_VERSION} \
        llvm-${LLVM_VERSION} \
        nsis \
    && rm -rf /var/lib/apt/lists/*

COPY --from=nsis-headers /usr/share/nsis/Include/Win/RestartManager.nsh /usr/share/nsis/Include/Win/

# Makes clang-cl, lld-link, llvm-lib and llvm-rc available in login shells too.
# clang works as clang-cl when it is called by that name.
ENV PATH="${PATH}:/usr/lib/llvm-${LLVM_VERSION}/bin"
RUN ln -s clang /usr/lib/llvm-${LLVM_VERSION}/bin/clang-cl \
    && echo "export PATH=\"\$PATH:/usr/lib/llvm-${LLVM_VERSION}/bin\"" > /etc/profile.d/llvm.sh

# Creates the mount points of the cache volumes beforehand, so that they belong to the user vscode
RUN install -d -o vscode -g vscode \
    /var/cache/cargo-target \
    /var/cache/xwin \
    /home/vscode/.cache \
    /home/vscode/.cache/tauri

USER vscode
RUN rustup component add clippy rust-analyzer rust-src rustfmt \
    && rustup target add x86_64-pc-windows-msvc \
    && CARGO_TARGET_DIR=/tmp/cargo-install cargo install --locked \
        tauri-cli@${TAURI_CLI_VERSION} \
        cargo-xwin@${CARGO_XWIN_VERSION} \
        tauri-driver@${TAURI_DRIVER_VERSION} \
    && rm -rf /tmp/cargo-install "${CARGO_HOME}"/registry/*
USER root

# Build output lives in the volume: faster than the bind mount and apart from builds on the host
ENV CARGO_TARGET_DIR=/var/cache/cargo-target
# Microsoft's CRT and Windows SDK as downloaded by cargo-xwin
ENV XWIN_CACHE_DIR=/var/cache/xwin
# There is no FUSE in the container; the AppImage tools extract themselves instead
ENV APPIMAGE_EXTRACT_AND_RUN=1
