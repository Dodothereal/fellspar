# Source from the root of the isolated performance checkout.
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
export CARGO_HOME="$PWD/.cache/cargo"
export CARGO_TARGET_DIR="$PWD/target"
export CARGO_NET_OFFLINE=true
export TMPDIR="$PWD/.cache/tmp/"
export FELLSPAR_HOME="$PWD/perf-evidence/bench-home"
export RUSTFLAGS="-C target-cpu=apple-m1 --remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=~"
