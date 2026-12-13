#!/bin/sh

mkdir -p ./Crayon.app/Contents/MacOS
mkdir -p ./Crayon.app/Contents/Resources
cp ./assets/Info.plist ./Crayon.app/Contents
cp ./target/release/crayon ./Crayon.app/Contents/MacOS
cp ./assets/crayon.icns ./Crayon.app/Contents/Resources
cp -R ./examples ./Crayon.app/Contents/Resources/examples
# Replace the linker's ad-hoc signature with a bundle one; otherwise macOS
# refuses to launch the app after the executable is replaced.
codesign --force --sign - ./Crayon.app
