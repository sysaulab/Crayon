#!/usr/bin/env bash
#
# Build Crayon from source and install Crayon.app.
#
# Usage:
#   ./install.sh [--prefix DIR]
#
# Steps:
#   1. Install the Xcode Command Line Tools if `cc` is missing.
#   2. Install Rust with rustup if `cargo` is missing.
#   3. Build the release binary and assemble Crayon.app (apple_app.sh).
#   4. Copy Crayon.app into DIR, /Applications by default. If that fails,
#      install into ~/Applications instead.
#
# Passing --prefix is handy for a local test install, e.g.
#   ./install.sh --prefix "$HOME/Applications"

set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
DEST="/Applications"

usage() {
  sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
  exit 0
}

die() {
  echo "install: $*" >&2
  exit 1
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --prefix|-p)
      [ "$#" -ge 2 ] || { echo "install: --prefix needs a directory" >&2; exit 1; }
      DEST="$2"; shift 2 ;;
    --prefix=*)
      DEST="${1#--prefix=}"; shift ;;
    -h|--help)
      usage ;;
    *)
      echo "install: unknown argument '$1' (try --help)" >&2; exit 1 ;;
  esac
done

[ "$(uname -s)" = "Darwin" ] || die "this installer only supports macOS"
[ -f "$ROOT/Cargo.toml" ] && [ -d "$ROOT/src" ] || \
  die "run this from the Crayon source checkout"

# --- Xcode Command Line Tools (compiler) --------------------------------
if ! xcrun --find cc >/dev/null 2>&1; then
  echo "==> Xcode Command Line Tools not found; requesting install..."
  xcode-select --install >/dev/null 2>&1 || true
  printf 'Waiting for the Command Line Tools installer to finish'
  waited=0
  while ! xcrun --find cc >/dev/null 2>&1; do
    [ "$waited" -lt 1800 ] || {
      printf '\n'
      die "Command Line Tools did not become available; finish the installer and rerun this script"
    }
    sleep 5
    waited=$((waited + 5))
    printf '.'
  done
  printf ' done\n'
fi

# --- Rust ---------------------------------------------------------------
if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
export PATH="$HOME/.cargo/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
  echo "==> Rust not found; installing with rustup..."
  command -v curl >/dev/null 2>&1 || die "curl is required to install Rust"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal
  export PATH="$HOME/.cargo/bin:$PATH"
  command -v cargo >/dev/null 2>&1 || \
    die "rustup finished but cargo is not available; open a new shell and rerun"
fi

# --- Build --------------------------------------------------------------
echo "==> Building Crayon (release)..."
(cd "$ROOT" && cargo build --release)

echo "==> Assembling Crayon.app..."
(cd "$ROOT" && ./apple_app.sh)

APP="$ROOT/Crayon.app"
[ -d "$APP" ] || die "apple_app.sh did not produce $APP"

# --- Install ------------------------------------------------------------
[ -n "$DEST" ] || die "--prefix needs a non-empty directory"

install_app() {
  local dest="$1"
  mkdir -p "$dest" 2>/dev/null || return 1
  [ -w "$dest" ] || return 1
  rm -rf "$dest/Crayon.app" || return 1
  ditto "$APP" "$dest/Crayon.app" || return 1
}

echo "==> Installing Crayon.app into $DEST..."
if ! install_app "$DEST"; then
  if [ "$DEST" = "/Applications" ]; then
    DEST="$HOME/Applications"
    echo "install: could not install into /Applications; using $DEST instead" >&2
    install_app "$DEST" || die "could not install into $DEST"
  else
    die "could not install into $DEST"
  fi
fi

echo "==> Installed $DEST/Crayon.app"
