#!/bin/sh
# Builds dist/Fellspar.app: optimised, with its icon, signed for this Mac.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=${CARGO_TARGET_DIR:-target}
cargo build --release --locked -p fellspar
app=dist/Fellspar.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/fellspar" "$app/Contents/MacOS/fellspar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
set="$work/icon.iconset"
mkdir -p "$set"
for size in 16 32 128 256 512; do
    "$app/Contents/MacOS/fellspar" icon "$set/icon_${size}x${size}.png" --size $size
    "$app/Contents/MacOS/fellspar" icon "$set/icon_${size}x${size}@2x.png" --size $((size * 2))
done
iconutil -c icns "$set" -o "$app/Contents/Resources/Fellspar.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Fellspar</string>
<key>CFBundleDisplayName</key><string>Fellspar</string>
<key>CFBundleIdentifier</key><string>game.fellspar</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleExecutable</key><string>fellspar</string>
<key>CFBundleIconFile</key><string>Fellspar</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.adventure-games</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
python3 tools/notices.py "$(rustc -vV | sed -n 's/^host: //p')" "$app/Contents/Resources/Notices"
codesign --force --sign - "$app"
echo "built $app ($version)"
