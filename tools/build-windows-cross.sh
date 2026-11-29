#!/bin/sh
# Cross-compile the Windows x64 build from macOS/Linux.
# Needs: rustup target x86_64-pc-windows-gnullvm and llvm-mingw (https://github.com/mstorsjo/llvm-mingw) on PATH.
#   rustup target add x86_64-pc-windows-gnullvm
#   export PATH=/path/to/llvm-mingw/bin:$PATH
# On Windows itself none of this is needed: just run `cargo build --release`.
set -e
cd "$(dirname "$0")/.."
# Keep the build machine's directories (and with them the user name) out of the binary's panic messages.
REMAP="--remap-path-prefix=$HOME=/home --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup --remap-path-prefix=$(pwd)=."
[ -n "$CARGO_TARGET_DIR" ] && REMAP="$REMAP --remap-path-prefix=$CARGO_TARGET_DIR=/target"
CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang \
RUSTFLAGS="-C target-feature=+crt-static $REMAP" \
cargo build --release --target x86_64-pc-windows-gnullvm "$@"
mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}/x86_64-pc-windows-gnullvm/release/dirtrunner.exe" dist/dirtrunner.exe
echo "dist/dirtrunner.exe ready"
