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

Open an existing world to see the new textures. Your buildings and inventory
carry over. Fellspar 0.6.0 uses the same save format as 0.5.0.

H opens the field guide. Press Esc to pause or adjust settings.
Press H then 9 for wildlife or 0 for building materials.
Hold Z to zoom in. Adjust Magnification in Settings to change the zoom.
Move with WASD, jump with Space, crouch with Shift and sprint with Ctrl.
Left click to mine or strike. Right click to use, eat or place.
Choose an item with 1 through 0 or the mouse wheel.
E opens the satchel and recipe book. Click a missing ingredient for its recipe.

Try a new Wander world on seed 2026. Press J, 1, then Enter to chart Briar Ring.
Right-click its bell to challenge Thornback. J also lists the three trials.
In Shape, press E and choose Vehicles. Right-click to deploy and take control.
C changes cameras and V exits. Cannons and rockets can destroy buildings.
Craft a Gramophone with a Chime, three Copper Bars and two planks.

Press M near home or use a waystone to travel to Cinderdeep or Skyreach.
You can always return to the Surface through the atlas.

Back up the whole world folder before upgrading an older save.
Opening a world from 0.1 through 0.4.0 also makes a playable backup inside it.
Use this build for the upgraded world. Copy the backup to a separate world
folder to play the original save in the older game.
Keep the realms folder with the world and use the newer game to reopen it.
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
