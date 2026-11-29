# Dev container for rs-timelog: Rust + Tauri 2, Linux native, Windows x86_64 by cross build.
# Debian Bookworm keeps the glibc requirement of locally built Linux packages low.

# Tauri's installer script needs Win\RestartManager.nsh, which Bookworm's NSIS 3.08 lacks.
FROM debian:trixie-slim AS nsis-headers
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends nsis-common

FROM mcr.microsoft.com/devcontainers/base:1-bookworm

ARG LLVM_VERSION=19
ARG MISE_VERSION=2026.11.14

RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        # Tauri 2: https://v2.tauri.app/start/prerequisites/
        build-essential \
        ca-certificates \
        curl \
        file \
        libayatana-appindicator3-dev \
        librsvg2-dev \
        libssl-dev \
        libwebkit2gtk-4.1-dev \
        libxdo-dev \
        pkg-config \
        python3 \
        wget \
        xz-utils \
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

# Install only the bootstrap executable in the image, outside the tool volume.
RUN set -eu; \
    case "$(dpkg --print-architecture)" in \
        amd64) arch=x64; sha=fdf945a962cd4a3217f8f6bc8d6bbbbd1c600d0b252cbd05f87652887e020baa ;; \
        arm64) arch=arm64; sha=073ce6409e68b875251c9bfc3d697568d8039f8008ee5c78a5fe08ca7e68ad51 ;; \
        *) exit 1 ;; \
    esac; \
    archive="mise-v${MISE_VERSION}-linux-${arch}.tar.xz"; \
    curl -fsSL "https://github.com/jdx/mise/releases/download/v${MISE_VERSION}/${archive}" -o "/tmp/${archive}"; \
    printf '%s  %s\n' "$sha" "/tmp/${archive}" | sha256sum -c -; \
    tar -xJf "/tmp/${archive}" -C /usr/local/bin --strip-components=2 mise/bin/mise; \
    rm "/tmp/${archive}"; \
    mise --version

# Makes clang-cl, lld-link, llvm-lib and llvm-rc available in login shells too.
# clang works as clang-cl when it is called by that name.
ENV PATH="${PATH}:/usr/lib/llvm-${LLVM_VERSION}/bin"
RUN ln -s clang /usr/lib/llvm-${LLVM_VERSION}/bin/clang-cl \
    && echo "export PATH=\"\$PATH:/usr/lib/llvm-${LLVM_VERSION}/bin\"" > /etc/profile.d/llvm.sh

# Creates the mount points of the cache volumes beforehand, so that they belong to the user vscode
RUN install -d -o vscode -g vscode \
    /var/cache/rs-timelog-tools \
    /var/cache/cargo-target \
    /var/cache/xwin \
    /home/vscode/.cache \
    /home/vscode/.cache/tauri

# All three live in one volume. mise's data alone would not retain rustup's toolchains.
ENV MISE_DATA_DIR=/var/cache/rs-timelog-tools/mise \
    RUSTUP_HOME=/var/cache/rs-timelog-tools/rustup \
    CARGO_HOME=/var/cache/rs-timelog-tools/cargo
ENV PATH="${MISE_DATA_DIR}/shims:${CARGO_HOME}/bin:${PATH}"

# Build output lives in the volume: faster than the bind mount and apart from builds on the host
ENV CARGO_TARGET_DIR=/var/cache/cargo-target
# Microsoft's CRT and Windows SDK as downloaded by cargo-xwin
ENV XWIN_CACHE_DIR=/var/cache/xwin
# There is no FUSE in the container; the AppImage tools extract themselves instead
ENV APPIMAGE_EXTRACT_AND_RUN=1
