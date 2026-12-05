#!/usr/bin/env bash
# Builds PulseSprite.app (and a .dmg) under dist/macos/.
#
#   tools/build/build_macos_release.sh [--skip-tests] [--version X.Y.Z] [--no-dmg]
#
# The .app is assembled directly from the release binary (no tauri-cli needed) and ad-hoc
# signed. For distribution to other Macs, re-sign with a Developer ID and notarize.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"
export PATH="$HOME/.cargo/bin:$PATH"

SKIP_TESTS=0
MAKE_DMG=1
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' app/src-tauri/Cargo.toml | head -1)"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-tests) SKIP_TESTS=1 ;;
    --no-dmg) MAKE_DMG=0 ;;
    --version) VERSION="$2"; shift ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

APP_NAME="PulseSprite"
BUNDLE_ID="com.pulsesprite.app"
ARCH="$(uname -m)"
OUT_DIR="$REPO_ROOT/dist/macos"
APP_DIR="$OUT_DIR/$APP_NAME.app"
DMG_PATH="$OUT_DIR/$APP_NAME-v$VERSION-macos-$ARCH.dmg"

if [[ $SKIP_TESTS -eq 0 ]]; then
  echo "[1/4] Running Rust workspace tests..."
  cargo test --workspace
else
  echo "[1/4] Skipping tests (--skip-tests)."
fi

echo "[2/4] Building release binary..."
cargo build --release -p pulsesprite
BIN="$REPO_ROOT/target/release/$APP_NAME"
[[ -x "$BIN" ]] || { echo "missing release binary: $BIN" >&2; exit 1; }

echo "[3/4] Assembling $APP_NAME.app..."
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources/packs"
cp "$BIN" "$APP_DIR/Contents/MacOS/$APP_NAME"
cp "$REPO_ROOT/app/src-tauri/icons/icon.icns" "$APP_DIR/Contents/Resources/icon.icns"
cp -R "$REPO_ROOT/assets/packs/sprite_aqua_star" "$APP_DIR/Contents/Resources/packs/sprite_aqua_star"

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleExecutable</key><string>$APP_NAME</string>
    <key>CFBundleIconFile</key><string>icon</string>
    <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>$APP_NAME</string>
    <key>CFBundleDisplayName</key><string>$APP_NAME</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$APP_DIR"
codesign --verify --deep --strict "$APP_DIR"

if [[ $MAKE_DMG -eq 1 ]]; then
  echo "[4/4] Creating $(basename "$DMG_PATH")..."
  STAGE="$(mktemp -d)"
  trap 'rm -rf "$STAGE"' EXIT
  cp -R "$APP_DIR" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  rm -f "$DMG_PATH"
  hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
else
  echo "[4/4] Skipping dmg (--no-dmg)."
fi

echo "Done:"
echo "  $APP_DIR"
[[ $MAKE_DMG -eq 1 ]] && echo "  $DMG_PATH"
exit 0
