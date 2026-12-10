#!/bin/sh
# リリースビルドして dist/Code Viewer.app を作る。tauri-cli は不要。
set -eu

cd "$(dirname "$0")/.."
cargo build --release -p code-viewer

APP="dist/Code Viewer.app"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' app/Cargo.toml | head -1)
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/code-viewer "$APP/Contents/MacOS/code-viewer"
cp app/icons/icon.icns "$APP/Contents/Resources/icon.icns"
cp app/assets/mermaid.LICENSE "$APP/Contents/Resources/mermaid.LICENSE"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Code Viewer</string>
  <key>CFBundleDisplayName</key><string>Code Viewer</string>
  <key>CFBundleIdentifier</key><string>io.github.s-k0bayash1.codeviewer</string>
  <key>CFBundleExecutable</key><string>code-viewer</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

# ローカル実行用のアドホック署名
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true

du -sh "$APP"
echo "作成しました: $APP"
