#!/bin/sh
# Build the complete set of public downloads locally. Never publish a partial set.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname -sm)" = "Darwin arm64" ] || { echo "Use an Apple Silicon Mac." >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="$PWD/dist/v$version"
mkdir -p .cache/tmp dist
export TMPDIR="$PWD/.cache/tmp"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/downloads" "$stage/mac" "$stage/Fellspar"
app=dist/Fellspar.app
mac=Fellspar-macOS-arm64
win=Fellspar-Windows-x64
target=x86_64-pc-windows-gnullvm
RUSTFLAGS="-C target-cpu=apple-m1 --remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=~" tools/package-macos.sh
tools/build-windows.sh
cp "${CARGO_TARGET_DIR:-target}/$target/release/fellspar.exe" "$stage/Fellspar/Fellspar.exe"
python3 tools/notices.py "$target" "$stage/Fellspar/Notices"
if [ -f .cache/windows/llvm-mingw/LICENSE.TXT ]; then
    cp .cache/windows/llvm-mingw/LICENSE.TXT "$stage/Fellspar/Notices/LLVM.txt"
fi
cat > "$stage/Fellspar/Readme.txt" <<EOF
Fellspar $version | Windows x64

Extract the entire ZIP, then open Fellspar.exe.
Use a GPU with DirectX 12 or Vulkan. Worlds are stored in %APPDATA%\Fellspar.
Press E to craft, M for the atlas, and Esc for the menu.

Controls and source code
https://github.com/Dodothereal/fellspar/tree/v$version
EOF
(cd "$stage" && zip -q -X -r "downloads/$win.zip" Fellspar)
ditto --noextattr --norsrc "$app" "$stage/mac/Fellspar.app"
ditto -c -k --norsrc --noextattr --keepParent "$stage/mac/Fellspar.app" "$stage/downloads/$mac.zip"
ln -s /Applications "$stage/mac/Applications"
hdiutil create -quiet -volname "Fellspar $version" -srcfolder "$stage/mac" -format UDZO -fs HFS+ "$stage/downloads/$mac.dmg"
(
    cd "$stage/downloads"
    unzip -tq "$win.zip"
    unzip -tq "$mac.zip"
    hdiutil verify -quiet "$mac.dmg"
    shasum -a 256 "$win.zip" "$mac.zip" "$mac.dmg" > SHA256SUMS.txt
)
mkdir -p "$out"
cp "$stage/downloads/"* "$out/"
echo "Built $out"
