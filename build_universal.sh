#!/usr/bin/env bash
#
# Build Crayon.app for distribution as a universal (fat) binary containing
# both macOS x86_64 and arm64 (aarch64) slices.
#
# Usage:
#   ./build_universal.sh
#
# Produces ./Crayon.app with a lipo-combined Mach-O in Contents/MacOS/crayon.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

[ "$(uname -s)" = "Darwin" ] || { echo "build_universal: macOS only" >&2; exit 1; }

if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
export PATH="$HOME/.cargo/bin:$PATH"

command -v cargo >/dev/null 2>&1 || { echo "build_universal: cargo not found" >&2; exit 1; }

echo "==> Ensuring both macOS targets are installed..."
rustup target add x86_64-apple-darwin aarch64-apple-darwin

echo "==> Building x86_64 release..."
cargo build --release --target x86_64-apple-darwin

echo "==> Building arm64 release..."
cargo build --release --target aarch64-apple-darwin

mkdir -p target/universal

echo "==> Combining into a universal binary..."
lipo -create \
  target/x86_64-apple-darwin/release/crayon \
  target/aarch64-apple-darwin/release/crayon \
  -output target/universal/crayon

lipo -info target/universal/crayon

echo "==> Assembling Crayon.app..."
./apple_app.sh target/universal/crayon

echo "==> Built universal Crayon.app at $ROOT/Crayon.app"
