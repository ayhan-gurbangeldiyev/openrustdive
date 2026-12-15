#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
export MACOSX_DEPLOYMENT_TARGET=14.0
# Select a local development certificate without recording developer identity in Git.
identity=$(security find-identity -v -p codesigning | awk '/"Apple Development:/{print $2}')
if ! [[ "$identity" =~ ^[0-9A-Fa-f]{40}$ ]]; then
  echo "Exactly one valid Apple Development identity is required." >&2
  exit 1
fi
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
  codesign --force --timestamp=none --options runtime -s "$identity" "$1"
}
bundle "$helper" ord-ax-helper helper "OpenRustDive AX Sample"
hash=$(codesign -dvvv "$helper" 2>&1 | sed -n 's/^CDHash=//p')
[[ $hash =~ ^[0-9a-f]{40}$ ]]
ORD_AX_HELPER_CDHASH="$hash" "${build[@]}" --bin ord-ax-observer
bundle "$observer" ord-ax-observer observer.dev "OpenRustDive AX Observer"
codesign --verify --deep --strict "$observer"
# Keep one active development copy. Never overwrite an unrelated installation.
install="$HOME/Applications/OpenRustDive"
mkdir -p "$install"
dest="$install/OpenRustDive AX Observer.app"
[[ ! -L "$dest" && ! -L "$install" ]]
if [[ -e "$dest" ]]; then
  for pair in old new; do
    source="$observer"
    if [[ "$pair" == old ]]; then source="$dest"; fi
    codesign --verify --deep --strict "$source"
    codesign -dr- "$source" 2>&1 | sed -n 's/^designated => //p' > "$out/$pair.dr"
    [[ -s "$out/$pair.dr" ]] || exit 1
  done
  codesign --verify -R="$(cat "$out/old.dr")" "$observer"
  codesign --verify -R="$(cat "$out/new.dr")" "$dest"
  mv "$dest" "$out/previous.bundle"
fi
if ! mv "$observer" "$dest"; then
  if [[ -d "$out/previous.bundle" ]]; then mv "$out/previous.bundle" "$dest"; fi
  exit 1
fi
codesign --verify --deep --strict "$dest"
echo "$dest"
