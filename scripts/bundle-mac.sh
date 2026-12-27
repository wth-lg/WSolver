#!/bin/zsh
# Build a local WSolver.app with the CLI executable and a multiresolution Dock icon.
# Release signing and notarization are separate.
set -eu
cd "${0:A:h:h}"
cargo build --release --locked
bundle=target/WSolver.app
stage=$(mktemp -d target/.bundle.XXXXXX)
trap 'rm -rf "$stage"' EXIT
icons=$stage/WSolver.iconset
mkdir "$icons"
sips -s format png assets/WSolver.svg --out "$stage/master.png" >/dev/null
for size in 16 32 128 256 512; do
    base="$icons/icon_${size}x${size}"
    sips -Z "$size" "$stage/master.png" --out "$base.png" >/dev/null
    sips -Z "$((2 * size))" "$stage/master.png" --out "$base@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$stage/WSolver.icns"
cat > "$stage/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>WSolver</string>
    <key>CFBundleDisplayName</key><string>WSolver</string>
    <key>CFBundleIdentifier</key><string>gg.wsolver.desktop</string>
    <key>CFBundleExecutable</key><string>wsolver</string>
    <key>CFBundleIconFile</key><string>WSolver.icns</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleVersion</key><string>2</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$stage/Info.plist"
install -m 755 target/release/wsolver "$stage/wsolver"
contents=$bundle/Contents
if [[ -e $contents/_CodeSignature ]]; then
    echo "Move the signed $bundle out of target before building a local copy." >&2
    exit 1
fi
mkdir -p "$contents/MacOS" "$contents/Resources"
mv -f "$stage/WSolver.icns" "$contents/Resources/"
mv -f "$stage/wsolver" "$contents/MacOS/"
mv -f "$stage/Info.plist" "$contents/"
echo "$bundle"
