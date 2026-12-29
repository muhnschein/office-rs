#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
image=mirror.gcr.io/coderus/sailfishos-platform-sdk-aarch64@sha256:e5f7596d14502746b308c3dde36f65fc25d7f76c45a01acaed56a1f55b76f592
out=$(mktemp -d)
cp -r "$here/qml" "$here/samples" "$here/bed" "$out/"
cp "$here/target/aarch64-unknown-linux-gnu/release/harbour-edittrial" "$out/app"
chmod -R a+rX "$out"
docker run --rm -v "$out:/b:ro" "$image" bash -c '
cp -r /b ~/w; chmod -R u+w ~/w; mkdir -p ~/w/h; cd ~/w
sb2 -t SailfishOS-5.2.0.15-aarch64 env QML_NO_TOUCH_COMPRESSION=1 QT_LOGGING_TO_CONSOLE=1 HOME="$HOME/w/h" QT_QPA_PLATFORM=minimal ./app "$HOME/w/qml/main.qml" "$HOME/w/bed/$1.txt" "$HOME/w/samples" "$2"
' bed "$1" "$2" 2>&1 | grep -vE "pixel ratio|DPI|dconf|dbus|D-Bus"
rm -rf "$out"
