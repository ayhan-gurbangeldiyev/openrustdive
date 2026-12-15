#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=14.0
target=aarch64-apple-darwin
build=(cargo build --locked --release --target "$target" -p ord-ax-lab)
"${build[@]}" --bin ord-ax-helper
out=$(mktemp -d "$PWD/target/ax.XXXXXX")
observer="$out/OpenRustDive AX Observer.app"
helper="$observer/Contents/Helpers/AXSample.app"
bundle() {
  mkdir -p "$1/Contents/MacOS"
  cp "$CARGO_TARGET_DIR/$target/release/$2" "$1/Contents/MacOS/$2"
  cat > "$1/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$2</string>
<key>CFBundleIdentifier</key><string>org.openrustdive.ax.$3</string>
<key>CFBundleName</key><string>$4</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
  codesign --force --timestamp=none -s - "$1"
}
bundle "$helper" ord-ax-helper helper "OpenRustDive AX Sample"
hash=$(codesign -dvvv "$helper" 2>&1 | sed -n 's/^CDHash=//p')
[[ $hash =~ ^[0-9a-f]{40}$ ]]
ORD_AX_HELPER_CDHASH="$hash" "${build[@]}" --bin ord-ax-observer
bundle "$observer" ord-ax-observer observer "OpenRustDive AX Observer"
codesign --verify --deep --strict "$observer"
echo "$observer"
