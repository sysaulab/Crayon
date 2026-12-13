#!/usr/bin/env bash
# Build the Windows release binary and package it (exe + examples) into an MSI.
#
# Requires: Rust x86_64-pc-windows-gnu toolchain (see build_universal.sh for the
# macOS side) and msitools' wixl (`brew install msitools`). The MSI is written
# to dist/Crayon-<version>.msi.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

VERSION="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
TARGET="x86_64-pc-windows-gnu"
EXE="$ROOT/target/$TARGET/release/crayon.exe"
OUT_DIR="$ROOT/dist"
OUT="$OUT_DIR/Crayon-$VERSION.msi"

echo "==> Building release binary for $TARGET"
cargo build --release --target "$TARGET"

echo "==> Generating WiX source"
WXS="$(mktemp -t crayon).wxs"
python3 "$ROOT/packaging/windows/gen_wxs.py" "$EXE" > "$WXS"

echo "==> Building MSI"
mkdir -p "$OUT_DIR"
if ! command -v wixl >/dev/null 2>&1; then
    echo "error: wixl not found; install it with: brew install msitools" >&2
    exit 1
fi
wixl -o "$OUT" "$WXS"
rm -f "$WXS"

echo "==> Wrote $OUT"
