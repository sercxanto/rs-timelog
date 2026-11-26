# DevContainer für rs-timelog: Rust + Tauri 2, Linux nativ, Windows x86_64 per Cross-Build.
# Debian Bookworm hält die glibc-Anforderung lokal gebauter Linux-Pakete niedrig.

# Tauris Installer-Skript braucht Win\RestartManager.nsh, das in Bookworms NSIS 3.08 fehlt.
FROM debian:trixie-slim AS nsis-headers
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends nsis-common

FROM mcr.microsoft.com/devcontainers/rust:2.1-bookworm

ARG TAURI_CLI_VERSION=2.12.6
ARG CARGO_XWIN_VERSION=0.24.2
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
        # AppImage-Paketierung
        patchelf \
        xdg-utils \
        # Windows-Cross-Build: https://v2.tauri.app/distribute/windows-installer/
        # LLVM aus Bookworm in neuer Version, das Standardpaket (14) ist für das Windows-SDK alt.
        clang-${LLVM_VERSION} \
        lld-${LLVM_VERSION} \
        llvm-${LLVM_VERSION} \
        nsis \
    && rm -rf /var/lib/apt/lists/*

COPY --from=nsis-headers /usr/share/nsis/Include/Win/RestartManager.nsh /usr/share/nsis/Include/Win/

# clang-cl, lld-link, llvm-lib und llvm-rc auch in Login-Shells verfügbar machen.
# clang arbeitet als clang-cl, wenn es unter diesem Namen aufgerufen wird.
ENV PATH="${PATH}:/usr/lib/llvm-${LLVM_VERSION}/bin"
RUN ln -s clang /usr/lib/llvm-${LLVM_VERSION}/bin/clang-cl \
    && echo "export PATH=\"\$PATH:/usr/lib/llvm-${LLVM_VERSION}/bin\"" > /etc/profile.d/llvm.sh

# Mountpunkte der Cache-Volumes vorab anlegen, damit sie dem Benutzer vscode gehören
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
    && rm -rf /tmp/cargo-install "${CARGO_HOME}"/registry/*
USER root

# Build-Ausgaben liegen im Volume: schneller als der Bind-Mount und getrennt von Host-Builds
ENV CARGO_TARGET_DIR=/var/cache/cargo-target
# Von cargo-xwin heruntergeladenes Microsoft-CRT und Windows-SDK
ENV XWIN_CACHE_DIR=/var/cache/xwin
# Im Container gibt es kein FUSE; die AppImage-Werkzeuge entpacken sich stattdessen
ENV APPIMAGE_EXTRACT_AND_RUN=1
