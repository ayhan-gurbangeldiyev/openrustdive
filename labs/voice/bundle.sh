#!/bin/bash
# Local Apple Silicon developer build. No upload, release signing or notarization.
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo build --release --locked --target aarch64-apple-darwin
out=$(mktemp -d "$CARGO_TARGET_DIR/demo.XXXXXX")
app="$out/OpenRustDive Alpha Voice.app"
contents="$app/Contents"
icons="$out/Amber.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
cp target/aarch64-apple-darwin/release/amber-demo "$contents/MacOS/amber-demo"
cp LICENSE-UNICODE "$contents/Resources/"
cp ../../LICENSE-APACHE ../../LICENSE-MIT "$contents/Resources/"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        pixels=$((size * scale))
        suffix=""
        if [[ $scale == 2 ]]; then suffix="@2x"; fi
        sips -z "$pixels" "$pixels" ../../branding/OpenRustDiveLogo-transparent.png \
            --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
    done
done
sips -g hasAlpha "$icons/icon_512x512@2x.png" | grep -q "hasAlpha: yes"
iconutil -c icns "$icons" -o "$contents/Resources/Amber.icns"
cat > "$contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>amber-demo</string>
<key>CFBundleName</key><string>OpenRustDive Alpha Voice</string>
<key>CFBundleIdentifier</key><string>com.ayhangurbangeldiyev.openrustdive.alphavoice</string>
<key>CFBundleIconFile</key><string>Amber.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSMicrophoneUsageDescription</key><string>Türkçe sesli sohbet açıkken ortam sesi dahil mikrofon sesini Gemini Live hizmetine iletir.</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
echo "$app"
