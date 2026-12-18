#!/bin/sh
set -eu

BINARY="${1:-./target/release/crayon}"
ENTITLEMENTS="./assets/Crayon.entitlements"

mkdir -p ./Crayon.app/Contents/MacOS
mkdir -p ./Crayon.app/Contents/Resources
cp ./assets/Info.plist ./Crayon.app/Contents
cp "$BINARY" ./Crayon.app/Contents/MacOS/crayon
cp ./assets/crayon.icns ./Crayon.app/Contents/Resources
# Replace the bundled examples wholesale. Copying into an existing directory
# would nest the tree (`Resources/examples/examples`), leaving the app reading
# a stale top-level copy and hiding newly added games from the Games menu.
rm -rf ./Crayon.app/Contents/Resources/examples
cp -R ./examples ./Crayon.app/Contents/Resources/examples

# Keep the bundle version in sync with Cargo.toml.
VERSION="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)"
if [ -n "$VERSION" ]; then
    plutil -replace CFBundleShortVersionString -string "$VERSION" ./Crayon.app/Contents/Info.plist
    plutil -replace CFBundleVersion -string "$VERSION" ./Crayon.app/Contents/Info.plist
fi

# Optional App Store overrides. Set BUNDLE_ID to a registered identifier and
# PROVISIONING_PROFILE to the downloaded .provisionprofile before building for
# the App Store.
if [ -n "${BUNDLE_ID:-}" ]; then
    plutil -replace CFBundleIdentifier -string "$BUNDLE_ID" ./Crayon.app/Contents/Info.plist
    plutil -replace UTExportedTypeDeclarations.0.UTTypeIdentifier \
        -string "$BUNDLE_ID.script" ./Crayon.app/Contents/Info.plist
    plutil -replace CFBundleDocumentTypes.0.LSItemContentTypes.0 \
        -string "$BUNDLE_ID.script" ./Crayon.app/Contents/Info.plist
    plutil -replace UTExportedTypeDeclarations.1.UTTypeIdentifier \
        -string "$BUNDLE_ID.cram" ./Crayon.app/Contents/Info.plist
    plutil -replace CFBundleDocumentTypes.2.LSItemContentTypes.0 \
        -string "$BUNDLE_ID.cram" ./Crayon.app/Contents/Info.plist
    plutil -replace UTExportedTypeDeclarations.2.UTTypeIdentifier \
        -string "$BUNDLE_ID.crapp" ./Crayon.app/Contents/Info.plist
    plutil -replace CFBundleDocumentTypes.3.LSItemContentTypes.0 \
        -string "$BUNDLE_ID.crapp" ./Crayon.app/Contents/Info.plist
fi
if [ -n "${PROVISIONING_PROFILE:-}" ] && [ -f "$PROVISIONING_PROFILE" ]; then
    cp "$PROVISIONING_PROFILE" ./Crayon.app/Contents/embedded.provisionprofile
fi

# App Sandbox requires the entitlements. Local builds use an ad-hoc signature;
# App Store/TestFlight builds set CODESIGN_IDENTITY to an Apple Distribution
# identity, which also enables the hardened runtime.
IDENTITY="${CODESIGN_IDENTITY:--}"
if [ "$IDENTITY" = "-" ]; then
    codesign --force --sign - --entitlements "$ENTITLEMENTS" ./Crayon.app
else
    codesign --force --options runtime --entitlements "$ENTITLEMENTS" \
        --sign "$IDENTITY" ./Crayon.app
fi
