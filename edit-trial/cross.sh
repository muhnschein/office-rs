#!/bin/sh
set -eu
sdk=$(cd "$1" && pwd)
shift
triple=aarch64-unknown-linux-gnu
mkdir -p "$sdk/linklib/pkgconfig"
gcc="$sdk/bin/aarch64-meego-linux-gnu-gcc"
ln -sf "$sdk/sysroot/usr/lib64/libfontconfig.so.1" "$sdk/linklib/libfontconfig.so"
cat > "$sdk/linklib/pkgconfig/fontconfig.pc" <<PC
Name: fontconfig
Description: libfontconfig.so.1 of the Sailfish OS target
Version: 2.14
Libs: -L$sdk/linklib -lfontconfig
Cflags:
PC
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$gcc"
export TARGET_CC="$gcc"
export TARGET_CXX="$sdk/bin/aarch64-meego-linux-gnu-g++"
export TARGET_AR="$sdk/bin/aarch64-meego-linux-gnu-ar"
export QT_INCLUDE_PATH="$sdk/sysroot/usr/include/qt5"
export QT_LIBRARY_PATH="$sdk/sysroot/usr/lib64"
export SAILFISHAPP_INCLUDE_PATH="$sdk/sysroot/usr/include/sailfishapp"
export PKG_CONFIG_ALLOW_CROSS=1
export TARGET_PKG_CONFIG_LIBDIR="$sdk/linklib/pkgconfig"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-Wl,--as-needed -C link-arg=-Wl,-z,relro,-z,now"
export CARGO_INCREMENTAL=0
cd "$(dirname "$0")"
exec cargo build --profile "${PROFILE:-release}" --locked --target "$triple" "$@"
