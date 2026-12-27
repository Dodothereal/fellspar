#!/bin/sh
# Cross-compile the Windows release from a Mac with a native icon painter.
set -eu
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnullvm
export PATH="$PWD/.cache/windows/llvm-mingw/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export AR_x86_64_pc_windows_gnullvm=llvm-ar
export RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=~"
if [ -d ".cache/windows/lib/rustlib/$target" ]; then
    RUSTFLAGS="$RUSTFLAGS --sysroot=$PWD/.cache/windows"
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
res="$PWD/.cache/windows/resource"
mkdir -p "$res"
python3 tools/windows-resource.py "${CARGO_TARGET_DIR:-target}/release/fellspar" "$version" "$res"
(cd "$res" && x86_64-w64-mingw32-windres Fellspar.rc -O coff -o Fellspar.o)
cargo rustc --release --locked -p fellspar --target "$target" --bin fellspar -- \
    -C "link-arg=$res/Fellspar.o" -C link-arg=-Wl,--subsystem,windows
