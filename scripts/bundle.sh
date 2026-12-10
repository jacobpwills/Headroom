#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_NAME="Headroom"
BUNDLE_ID="com.jacobpwills.headroom"
DIST_DIR="$ROOT_DIR/dist"
APP_BUNDLE="$DIST_DIR/$APP_NAME.app"
CONTENTS="$APP_BUNDLE/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RESOURCES_DIR="$CONTENTS/Resources"

if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
  echo "==> Building release binary..."
  cargo build --release --manifest-path "$ROOT_DIR/Cargo.toml"
fi

echo "==> Creating $APP_BUNDLE..."
rm -rf "$APP_BUNDLE"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"

cp "$ROOT_DIR/target/release/headroom" "$MACOS_DIR/headroom"
chmod +x "$MACOS_DIR/headroom"

# Generate AppIcon.icns
TMP_ICON_DIR="$(mktemp -d /tmp/headroom-icon.XXXXXX)"
trap 'rm -rf "$TMP_ICON_DIR"' EXIT

BASE_PNG="$TMP_ICON_DIR/icon_1024.png"
ICONSET="$TMP_ICON_DIR/AppIcon.iconset"
mkdir -p "$ICONSET"

if swift "$ROOT_DIR/scripts/make_icon.swift" "$BASE_PNG" 2>/dev/null; then
  sips -z 16 16     "$BASE_PNG" --out "$ICONSET/icon_16x16.png"      >/dev/null
  sips -z 32 32     "$BASE_PNG" --out "$ICONSET/icon_16x16@2x.png"   >/dev/null
  sips -z 32 32     "$BASE_PNG" --out "$ICONSET/icon_32x32.png"      >/dev/null
  sips -z 64 64     "$BASE_PNG" --out "$ICONSET/icon_32x32@2x.png"   >/dev/null
  sips -z 128 128   "$BASE_PNG" --out "$ICONSET/icon_128x128.png"    >/dev/null
  sips -z 256 256   "$BASE_PNG" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
  sips -z 256 256   "$BASE_PNG" --out "$ICONSET/icon_256x256.png"    >/dev/null
  sips -z 512 512   "$BASE_PNG" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
  sips -z 512 512   "$BASE_PNG" --out "$ICONSET/icon_512x512.png"    >/dev/null
  cp "$BASE_PNG"                      "$ICONSET/icon_512x512@2x.png"
  iconutil -c icns "$ICONSET" -o "$RESOURCES_DIR/AppIcon.icns"
fi

cat > "$CONTENTS/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>Headroom</string>
    <key>CFBundleExecutable</key>
    <string>headroom</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Headroom</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

echo "==> Ad-hoc signing $APP_BUNDLE..."
codesign --force --deep --sign - "$APP_BUNDLE" >/dev/null 2>&1 || true

echo "==> Built: $APP_BUNDLE"
if [[ "${1:-}" == "--install" ]]; then
  echo "==> Installing to /Applications/$APP_NAME.app..."
  rm -rf "/Applications/$APP_NAME.app"
  cp -R "$APP_BUNDLE" "/Applications/$APP_NAME.app"
  echo "==> Installed to /Applications/$APP_NAME.app"
fi
