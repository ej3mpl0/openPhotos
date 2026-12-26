#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"

cargo test --locked -p openphotos-core

ARCH="${1:-$(uname -m)}"
case "$ARCH" in
  arm64|aarch64) TRIPLE=aarch64-apple-darwin; ARCH=arm64 ;;
  x86_64) TRIPLE=x86_64-apple-darwin ;;
  *) echo "unsupported arch $ARCH" >&2; exit 1 ;;
esac

rustup target add "$TRIPLE" >/dev/null
cargo build --locked --release -p openphotos-ffi --target "$TRIPLE"

LIB="$CARGO_TARGET_DIR/$TRIPLE/release/libopenphotos_ffi.a"
test -f "$LIB"

mkdir -p "dist/macos/$ARCH/OpenPhotos.app/Contents/MacOS" "dist/macos/$ARCH/OpenPhotos.app/Contents/Resources"
cp macos/OpenPhotos/Info.plist "dist/macos/$ARCH/OpenPhotos.app/Contents/Info.plist"
cp assets/braies.jpg assets/monument.jpg docs/images/openphotos.png "dist/macos/$ARCH/OpenPhotos.app/Contents/Resources/"

swiftc -O -target "${ARCH}-apple-macosx${MACOSX_DEPLOYMENT_TARGET}" \
  -import-objc-header macos/OpenPhotos/OpenPhotos.h \
  -I macos/OpenPhotos \
  macos/OpenPhotos/main.swift \
  macos/OpenPhotos/AppDelegate.swift \
  macos/OpenPhotos/ViewerView.swift \
  macos/OpenPhotos/Icons.swift \
  macos/OpenPhotos/Media.swift \
  macos/OpenPhotos/Editor.swift \
  macos/OpenPhotos/ViewerEditing.swift \
  macos/OpenPhotos/PrivateStore.swift \
  macos/OpenPhotos/Parity.swift \
  "$LIB" \
  -framework AppKit -framework ImageIO -framework AVFoundation -framework CoreMedia -framework CoreGraphics -framework CryptoKit -framework Security \
  -o "dist/macos/$ARCH/OpenPhotos.app/Contents/MacOS/OpenPhotos"

codesign --force --sign - "dist/macos/$ARCH/OpenPhotos.app"
echo "built dist/macos/$ARCH/OpenPhotos.app"

if [[ "$ARCH" == "$(uname -m)" || ( "$ARCH" == arm64 && "$(uname -m)" == arm64 ) ]]; then
  CHECK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/openphotos-check-save.XXXXXX")"
  trap 'rm -rf "$CHECK_DIR"' EXIT
  swiftc -parse-as-library \
    macos/OpenPhotos/Media.swift \
    macos/OpenPhotos/Editor.swift \
    tools/check-macos-save.swift \
    -framework AppKit -framework ImageIO -framework AVFoundation -framework CoreMedia -framework CoreVideo -framework AudioToolbox -framework CryptoKit \
    -o "$CHECK_DIR/check-save"
  "$CHECK_DIR/check-save"
fi
