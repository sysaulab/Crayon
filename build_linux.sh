#!/usr/bin/env bash
# Build (or check) Crayon for Linux — x86_64 and aarch64 — inside Docker.
#
# The arm64 build runs natively; the x86_64 build runs emulated via Docker
# Desktop. Enable "Rosetta for x86_64/amd64 emulation" in Docker Desktop for
# near-native x86_64 speed. Cargo's registry/git cache is persisted under
# `.docker/cargo` so repeated builds are fast.
#
# Usage: ./build_linux.sh [check|build]     (default: build = cargo build --release)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

MODE="${1:-build}"
case "$MODE" in
    check) CARGO_ARGS="check" ;;
    build) CARGO_ARGS="build --release" ;;
    *) echo "usage: $0 [check|build]" >&2; exit 1 ;;
esac

IMAGE_ARM="crayon-linux-builder:arm64"
IMAGE_AMD="crayon-linux-builder:amd64"
CACHE="$ROOT/.docker/cargo"
mkdir -p "$CACHE/registry" "$CACHE/git"

echo "==> Building builder images (this is slow the first time)"
docker build --platform linux/arm64 -t "$IMAGE_ARM" -f packaging/linux/Dockerfile .
docker build --platform linux/amd64 -t "$IMAGE_AMD" -f packaging/linux/Dockerfile .

run_build() {
    local image="$1" platform="$2" target="$3"
    echo "==> cargo $CARGO_ARGS --target $target ($platform)"
    docker run --rm --platform "$platform" \
        -u "$(id -u):$(id -g)" \
        -e HOME=/tmp \
        -v "$ROOT":/app \
        -v "$CACHE/registry":/usr/local/cargo/registry \
        -v "$CACHE/git":/usr/local/cargo/git \
        "$image" \
        cargo $CARGO_ARGS --target "$target"
}

run_build "$IMAGE_ARM" linux/arm64 aarch64-unknown-linux-gnu
run_build "$IMAGE_AMD" linux/amd64 x86_64-unknown-linux-gnu

if [ "$MODE" = "build" ]; then
    VERSION="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"

    stage_linux() {
        local arch="$1" target="$2"
        local out="$ROOT/dist/linux-$arch"
        rm -rf "$out"
        mkdir -p "$out/bin" \
                 "$out/share/crayon" \
                 "$out/share/applications" \
                 "$out/share/mime/packages" \
                 "$out/share/icons/hicolor/1024x1024/apps"
        cp "target/$target/release/crayon" "$out/bin/crayon"
        cp -R examples "$out/share/crayon/examples"
        cp packaging/linux/crayon.desktop "$out/share/applications/"
        cp packaging/linux/crayon.xml "$out/share/mime/packages/"
        cp assets/crayon.png \
           "$out/share/icons/hicolor/1024x1024/apps/crayon.png"
        tar -C "$ROOT/dist" -czf "$ROOT/dist/crayon-$VERSION-linux-$arch.tar.gz" \
            "linux-$arch"
        echo "==> Staged $out"
    }

    stage_linux aarch64 aarch64-unknown-linux-gnu
    stage_linux x86_64 x86_64-unknown-linux-gnu

    echo "==> Built binaries:"
    ls -lh target/aarch64-unknown-linux-gnu/release/crayon \
           target/x86_64-unknown-linux-gnu/release/crayon
    echo "==> Install a tree into a prefix, then refresh the caches:"
    echo "    update-mime-database PREFIX/share/mime"
    echo "    update-desktop-database PREFIX/share/applications"
    echo "    gtk-update-icon-cache PREFIX/share/icons/hicolor"
fi
