#!/usr/bin/env bash
#
# Package the current Crayon source tree as a Homebrew formula.
#
# Usage:
#   ./package_brew.sh [--output DIR] [--url URL] [--tap NAME]
#
# The script creates:
#   DIR/crayon-<version>.tar.gz   source archive (whole source, no .git/target)
#   DIR/crayon.rb                 Homebrew formula pointing at that archive
#
# By default the formula uses a file:// URL so it can be installed locally.
# For distribution, upload the tarball and rerun with --url <release URL>.
# Use --tap local/crayon to copy the formula into a local Homebrew tap.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
OUT="$ROOT/dist"
URL_OVERRIDE=""
TAP=""

usage() {
  sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'
  exit 0
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --output|-o)
      [ "$#" -ge 2 ] || { echo "package_brew: --output needs a directory" >&2; exit 1; }
      OUT="$2"; shift 2 ;;
    --output=*)
      OUT="${1#--output=}"; shift ;;
    --url)
      [ "$#" -ge 2 ] || { echo "package_brew: --url needs a URL" >&2; exit 1; }
      URL_OVERRIDE="$2"; shift 2 ;;
    --url=*)
      URL_OVERRIDE="${1#--url=}"; shift ;;
    --tap)
      [ "$#" -ge 2 ] || { echo "package_brew: --tap needs a tap name" >&2; exit 1; }
      TAP="$2"; shift 2 ;;
    --tap=*)
      TAP="${1#--tap=}"; shift ;;
    -h|--help)
      usage ;;
    *)
      echo "package_brew: unknown argument '$1' (try --help)" >&2; exit 1 ;;
  esac
done

if [ ! -f "$ROOT/Cargo.toml" ] || [ ! -d "$ROOT/src" ]; then
  echo "package_brew: run this from the Crayon source checkout" >&2
  exit 1
fi

NAME="$(awk -F'"' '/^name = "/ {print $2; exit}' "$ROOT/Cargo.toml")"
VERSION="$(awk -F'"' '/^version = "/ {print $2; exit}' "$ROOT/Cargo.toml")"
DESC="$(awk -F'"' '/^description = "/ {print $2; exit}' "$ROOT/Cargo.toml")"
LICENSE="$(awk -F'"' '/^license = "/ {print $2; exit}' "$ROOT/Cargo.toml")"
[ -n "$NAME" ] && [ -n "$VERSION" ] || {
  echo "package_brew: could not read package name/version from Cargo.toml" >&2
  exit 1
}
: "${DESC:=Crayon-style drawing app}"
: "${LICENSE:=MIT}"

# Homebrew descriptions are short, imperative-ish, and have no trailing period.
DESC="${DESC#A }"
DESC="${DESC#An }"
DESC="${DESC%\.}"
DESC="$(printf '%s' "${DESC:0:1}" | tr '[:lower:]' '[:upper:]')${DESC:1}"
DESC="${DESC//\"/\\\"}"

CLASS="$(printf '%s' "${NAME:0:1}" | tr '[:lower:]' '[:upper:]')${NAME:1}"

ORIGIN="$(git -C "$ROOT" remote get-url origin 2>/dev/null || true)"
case "$ORIGIN" in
  git@github.com:*) HOMEPAGE="https://github.com/${ORIGIN#git@github.com:}" ;;
  https://github.com/*) HOMEPAGE="$ORIGIN" ;;
  *) HOMEPAGE="https://github.com/sysaulab/Crayon" ;;
esac
HOMEPAGE="${HOMEPAGE%.git}"

mkdir -p "$OUT"
OUT_ABS="$(cd "$OUT" && pwd)"
if [ "$OUT_ABS" = "$ROOT" ]; then
  echo "package_brew: refusing to write packaging files at the repository root; use --output DIR" >&2
  exit 1
fi

# Path of the output directory relative to the repo, so old packaging files are
# not swept into the source archive.
OUT_REL=""
case "$OUT_ABS/" in
  "$ROOT"/*) OUT_REL="${OUT_ABS#"$ROOT"/}" ;;
esac

LIST="$OUT/.crayon-source-files"
: > "$LIST"
git -C "$ROOT" ls-files -co --exclude-standard -z |
while IFS= read -r -d '' path; do
  case "$path" in
    .DS_Store|*/.DS_Store) continue ;;
    .git/*|target/*|Crayon.app/*) continue ;;
  esac
  if [ -n "$OUT_REL" ]; then
    case "$path" in
      "$OUT_REL"/*) continue ;;
    esac
  fi
  [ -f "$ROOT/$path" ] && printf '%s\0' "$path"
done > "$LIST"

if [ ! -s "$LIST" ]; then
  echo "package_brew: no source files found (is this a git checkout?)" >&2
  exit 1
fi

STAGE="$OUT/$NAME-$VERSION"
TARBALL="$OUT/$NAME-$VERSION.tar.gz"
rm -rf "$STAGE"
mkdir -p "$STAGE"
while IFS= read -r -d '' path; do
  mkdir -p "$STAGE/$(dirname "$path")"
  cp -p "$ROOT/$path" "$STAGE/$path"
done < "$LIST"

(cd "$OUT" && COPYFILE_DISABLE=1 tar -czf "$TARBALL" "$NAME-$VERSION")
if ! tar -tzf "$TARBALL" | grep -q "^$NAME-$VERSION/Cargo.toml$"; then
  echo "package_brew: source archive was not created correctly" >&2
  exit 1
fi

if command -v shasum >/dev/null 2>&1; then
  SHA="$(shasum -a 256 "$TARBALL" | awk '{print $1}')"
else
  SHA="$(sha256sum "$TARBALL" | awk '{print $1}')"
fi

if [ -n "$URL_OVERRIDE" ]; then
  URL="$URL_OVERRIDE"
else
  # file:// URL for a formula that can be installed from this machine. Spaces
  # are the only characters that need escaping in a typical checkout path.
  URL="file://$(printf '%s' "$TARBALL" | sed 's/ /%20/g')"
fi

FORMULA="$OUT/$NAME.rb"
cat > "$FORMULA" <<RUBY
class $CLASS < Formula
  desc "$DESC"
  homepage "$HOMEPAGE"
  url "$URL"
  sha256 "$SHA"
  license "$LICENSE"
  version "$VERSION"

  depends_on :macos
  depends_on "rust" => :build

  def install
    system "cargo", "install", "--locked", "--root", prefix, "--path", "."
    pkgshare.install "docs", "examples"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/crayon --version")

    (testpath/"hello.crayon").write <<~EOS
      pen red 6
      circle 20 20 10
    EOS
    system bin/"crayon", "--crayon-to-lua", "hello.crayon", "hello.lua"
    assert_predicate testpath/"hello.lua", :exist?
    assert_match 'pen("red", 6)', (testpath/"hello.lua").read
  end
end
RUBY

rm -rf "$STAGE" "$LIST"

echo "Created:"
echo "  $TARBALL"
echo "  $FORMULA"
echo
echo "SHA256: $SHA"
echo
if command -v brew >/dev/null 2>&1; then
  echo "Install locally (Homebrew requires a tap, not a bare .rb path):"
  echo "  ./package_brew.sh --tap local/crayon"
  echo "  brew install --build-from-source local/crayon/$NAME"
else
  echo "Install locally:"
  echo "  brew tap-new local/crayon"
  echo "  cp \"$FORMULA\" \"\$(brew --repository local/crayon)/Formula/\""
  echo "  brew install --build-from-source local/crayon/$NAME"
fi
if [ -n "$TAP" ]; then
  if ! command -v brew >/dev/null 2>&1; then
    echo "package_brew: --tap requested but brew is not installed" >&2
    exit 1
  fi
  if ! brew tap-new "$TAP" >/dev/null 2>&1; then
    # The tap may already exist; use it rather than failing.
    :
  fi
  TAP_DIR="$(brew --repository "$TAP" 2>/dev/null || true)"
  if [ -z "$TAP_DIR" ] || [ ! -d "$TAP_DIR" ]; then
    echo "package_brew: could not create or find tap '$TAP'" >&2
    exit 1
  fi
  mkdir -p "$TAP_DIR/Formula"
  cp "$FORMULA" "$TAP_DIR/Formula/$NAME.rb"
  echo
  echo "Formula copied to tap '$TAP'."
  echo "Install with:"
  echo "  brew install --build-from-source $TAP/$NAME"
fi
if [ -z "$URL_OVERRIDE" ]; then
  echo
  echo "To distribute it, upload the tarball and regenerate the formula with:"
  echo "  ./package_brew.sh --url https://example.com/$NAME-$VERSION.tar.gz"
fi
