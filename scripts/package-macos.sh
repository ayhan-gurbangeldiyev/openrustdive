#!/bin/bash
# Local developer build. No identity lookup, network upload or notarization.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo build --release --locked --target aarch64-apple-darwin -p openrustdive
out=$(mktemp -d "$PWD/target/preview.XXXXXX")
app="$out/OpenRustDive.app"
contents="$app/Contents"
icons="$out/OpenRustDive.iconset"
mkdir -p "$contents/MacOS" "$contents/Resources" "$icons"
cp target/aarch64-apple-darwin/release/openrustdive "$contents/MacOS/OpenRustDive"
cp LICENSE-APACHE LICENSE-MIT docs/THIRD-PARTY.md "$contents/Resources/"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    pixels=$((size * scale))
    suffix=""
    if [[ $scale == 2 ]]; then suffix="@2x"; fi
    sips -z "$pixels" "$pixels" branding/app-icon-1024.png \
      --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
  done
done
iconutil -c icns "$icons" -o "$contents/Resources/OpenRustDive.icns"
cat > "$contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>OpenRustDive</string>
<key>CFBundleName</key><string>OpenRustDive</string>
<key>CFBundleIdentifier</key><string>com.ayhangurbangeldiyev.openrustdive.preview</string>
<key>CFBundleIconFile</key><string>OpenRustDive.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
minos=$(otool -l "$contents/MacOS/OpenRustDive" | awk '$1 == "minos" {print $2}')
declared=$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$contents/Info.plist")
[[ "$minos" == "$declared" ]] || { echo "Deployment mismatch: $minos vs $declared" >&2; exit 1; }
echo "Mach-O and bundle agree on macOS $minos"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict "$app"
archive="$out/OpenRustDive-0.1.0-alpha.1-arm64-adhoc.zip"
ditto -c -k --keepParent "$app" "$archive"
shasum -a 256 "$archive"
echo "$app"
