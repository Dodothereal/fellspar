# Release checklist

Build on an Apple Silicon Mac with stable Rust, Python 3, Xcode Command Line Tools and [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw/releases). Put the LLVM-MinGW bin directory on PATH or unpack the toolchain at `.cache/windows/llvm-mingw`. Install the matching Rust standard library with `rustup target add x86_64-pc-windows-gnullvm` or stage its `lib/rustlib/x86_64-pc-windows-gnullvm` directory under `.cache/windows`.

1. Set the workspace version in `Cargo.toml`, refresh `Cargo.lock` if needed and run `cargo test --workspace --locked`.
2. Run `tools/release.sh` from the checkout. It builds the Mac app and uses its icon painter for the Windows executable. The Windows target uses the default x64 CPU baseline. The script creates the Mac DMG, Mac ZIP, Windows ZIP and SHA-256 manifest in `dist/v<version>`.
3. Extract both archives. Verify the app signature and run the extracted Mac binary with `playtest`. Check the Windows executable's architecture, imports, version and icon. Run it on Windows when available. State any missing runtime checks in the release notes.
4. Commit and push the verified sources. Create an annotated tag matching the version and push it. Attach all four files to one GitHub release with installation instructions and signing status. Keep the filenames stable for the README download links.
5. Download the published assets anonymously. Check them against the local SHA-256 manifest and confirm that the tag resolves to the intended commit.

The packaging tools produce an ad hoc Mac signature and an unsigned Windows executable. They do not upload files or use signing credentials.
