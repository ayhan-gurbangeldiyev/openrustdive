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
cp assets/lobe-icons-license.txt LICENSE-UNICODE "$contents/Resources/"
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
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleName</key><string>OpenRustDive Alpha Voice</string>
<key>CFBundleIdentifier</key><string>com.ayhangurbangeldiyev.openrustdive.alphavoice</string>
<key>CFBundleIconFile</key><string>Amber.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSMicrophoneUsageDescription</key><string>During voice sessions, microphone audio including ambient sound is sent to Gemini Live.</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
mkdir -p "$contents/Resources/en.lproj" "$contents/Resources/tr.lproj"
echo '"NSMicrophoneUsageDescription" = "Voice sessions send microphone audio including ambient sound to Gemini Live.";' > "$contents/Resources/en.lproj/InfoPlist.strings"
echo '"NSMicrophoneUsageDescription" = "Sesli oturum sırasında ortam sesi dahil mikrofon sesi Gemini Live hizmetine gönderilir.";' > "$contents/Resources/tr.lproj/InfoPlist.strings"
plutil -lint "$contents"/Resources/*.lproj/InfoPlist.strings
plutil -lint "$contents/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
echo "$app"
