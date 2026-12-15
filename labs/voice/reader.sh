#!/bin/bash
# Optional, standalone local OCR app. No microphone or Gemini session.
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=15.2
cargo build --locked --release --features reader --bin window-reader --target aarch64-apple-darwin
out=$(mktemp -d "$CARGO_TARGET_DIR/reader.XXXXXX")
app="$out/OpenRustDive Window Reader.app"
c="$app/Contents"
mkdir -p "$c/MacOS" "$c/Resources"
cp "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/window-reader" "$c/MacOS/"
cp LICENSE-UNICODE ../../LICENSE-APACHE ../../LICENSE-MIT "$c/Resources/"
mkdir "$out/Amber.iconset"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        pixels=$((size * scale))
        suffix=""
        if [[ $scale == 2 ]]; then suffix="@2x"; fi
        sips -z "$pixels" "$pixels" ../../branding/OpenRustDiveLogo-transparent.png \
            --out "$out/Amber.iconset/icon_${size}x${size}${suffix}.png" >/dev/null
    done
done
iconutil -c icns "$out/Amber.iconset" -o "$c/Resources/Amber.icns"
cat > "$c/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>window-reader</string>
<key>CFBundleName</key><string>OpenRustDive Window Reader</string>
<key>CFBundleIdentifier</key><string>com.ayhangurbangeldiyev.openrustdive.reader</string>
<key>CFBundleIconFile</key><string>Amber.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>LSMinimumSystemVersion</key><string>15.2</string>
<key>NSMicrophoneUsageDescription</key><string>Seçtiğin pencere hakkında Türkçe sorularını yalnızca bu Mac’te dinlemek için.</string>
<key>NSSpeechRecognitionUsageDescription</key><string>Türkçe sorularını yalnızca cihazda metne dönüştürmek için.</string>
<key>NSScreenCaptureUsageDescription</key><string>Seçtiğin tek pencerenin yazıları bu Mac’te tanınır ve Türkçe seslendirilir.</string>
</dict></plist>
PLIST
plutil -lint "$c/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
echo "$app"
