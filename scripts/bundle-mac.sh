#!/bin/zsh
# Build and verify a local, ad hoc signed WSolver.app. Distribution signing is separate.
set -euo pipefail
cd "${0:A:h:h}"

metadata=$(cargo metadata --locked --no-deps --format-version 1)
version=$(plutil -extract packages.0.version raw - <<< "$metadata")
target_dir=$(plutil -extract target_directory raw - <<< "$metadata")
if [[ ! $version =~ '^[0-9]+[.][0-9]+[.][0-9]+$' || $version == 0.0.0 ]]; then
    echo "Expected a stable Cargo version MAJOR.MINOR.PATCH above 0.0.0, got $version." >&2
    exit 1
fi
if ! build=$(plutil -extract packages.0.metadata.macos.build raw -expect integer - <<< "$metadata" 2>/dev/null) ||
    [[ ! $build =~ '^[1-9][0-9]*$' ]]; then
    echo "Expected a positive integer for package.metadata.macos.build in Cargo.toml." >&2
    exit 1
fi

bundle=target/WSolver.app
if [[ -e $bundle || -L $bundle ]]; then
    if [[ -L $bundle || $(plutil -extract CFBundleIdentifier raw "$bundle/Contents/Info.plist") != gg.wsolver.desktop ]]; then
        echo "Refusing to replace an unrecognized $bundle." >&2
        exit 1
    fi
    if [[ -e $bundle/Contents/_CodeSignature ]] &&
        ! codesign -dv "$bundle" 2>&1 | grep -Fx 'Signature=adhoc' >/dev/null; then
        echo "Move the signed $bundle out of target before building a local copy." >&2
        exit 1
    fi
fi

cargo build --release --locked --bin wsolver
mkdir -p target
stage=$(mktemp -d target/.bundle.XXXXXX)
cleanup() {
    if [[ -d $stage/previous.app && ! -e $bundle ]]; then
        mv "$stage/previous.app" "$bundle" || return 1
    fi
    rm -rf "$stage"
}
trap cleanup EXIT
contents=$stage/WSolver.app/Contents
mkdir -p "$contents/MacOS" "$contents/Resources"
install -m 755 "$target_dir/release/wsolver" "$contents/MacOS/wsolver"
icons=$stage/WSolver.iconset
mkdir "$icons"
sips -s format png assets/WSolver.svg --out "$stage/master.png" >/dev/null
for size in 16 32 128 256 512; do
    base="$icons/icon_${size}x${size}"
    sips -Z "$size" "$stage/master.png" --out "$base.png" >/dev/null
    sips -Z "$((2 * size))" "$stage/master.png" --out "$base@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$contents/Resources/WSolver.icns"
plist=$contents/Info.plist
cat > "$plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>WSolver</string>
    <key>CFBundleDisplayName</key><string>WSolver</string>
    <key>CFBundleIdentifier</key><string>gg.wsolver.desktop</string>
    <key>CFBundleExecutable</key><string>wsolver</string>
    <key>CFBundleIconFile</key><string>WSolver.icns</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -insert CFBundleShortVersionString -string "$version" "$plist"
plutil -insert CFBundleVersion -string "$build" "$plist"
plutil -lint "$plist"
codesign --force --sign - --timestamp=none "$stage/WSolver.app"
codesign --verify --strict "$stage/WSolver.app"

if [[ -e $bundle ]]; then
    mv "$bundle" "$stage/previous.app"
fi
mv "$stage/WSolver.app" "$bundle"
echo "$bundle"
