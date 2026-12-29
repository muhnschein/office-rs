#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
sdk=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
root=$(cd "$(dirname "$0")/../.." && pwd)
triple=aarch64-unknown-linux-gnu
package=${3:-harbour-office-rs}
features=
[ "$package" != harbour-office-rs ] || features=sailfish
gcc="$sdk/bin/aarch64-meego-linux-gnu-gcc"

export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$gcc"
export TARGET_CC="$gcc"
export TARGET_CXX="$sdk/bin/aarch64-meego-linux-gnu-g++"
export TARGET_AR="$sdk/bin/aarch64-meego-linux-gnu-ar"
export QT_INCLUDE_PATH="$sdk/sysroot/usr/include/qt5"
export QT_LIBRARY_PATH="$sdk/sysroot/usr/lib64"
export SAILFISHAPP_INCLUDE_PATH="$sdk/sysroot/usr/include/sailfishapp"
mkdir -p "$out/link"
ln -sf "$sdk/sysroot/usr/lib64/libfontconfig.so.1" "$out/link/libfontconfig.so"
cat > "$out/link/fontconfig.pc" <<PC
Name: fontconfig
Description: Sailfish OS target's own library
Version: 2.14
Libs: -L$out/link -lfontconfig
Cflags:
PC
export PKG_CONFIG_ALLOW_CROSS=1
export TARGET_PKG_CONFIG_LIBDIR="$out/link"
rust_maps=""
c_maps=""
map() {
    rust_maps="$rust_maps --remap-path-prefix=$1=$2"
    c_maps="$c_maps -ffile-prefix-map=$1=$2"
}
map "$sdk" /sdk
map "${CARGO_HOME:-$HOME/.cargo}" /cargo
export TARGET_CFLAGS="$c_maps"
export TARGET_CXXFLAGS="$c_maps"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-Wl,--as-needed -C link-arg=-Wl,-z,relro,-z,now$rust_maps"
export CARGO_TARGET_DIR="$out/target"
export CARGO_INCREMENTAL=0

cd "$root"
rustup target add "$triple" > /dev/null
cargo build --release --locked --target "$triple" -p "$package" --features "$features"
cp -f "$CARGO_TARGET_DIR/$triple/release/$package" "$out/$package"
ls -l "$out/$package"
