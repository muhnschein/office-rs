#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
: "${SDK_IMAGE:?}" "${TARGET:?}"
VALIDATOR_COMMIT=f4f085718c419cae10a1102f9e6b9894fcc25f29
name=harbour-alcedo

if [ "${1:-}" != --in-sdk ]; then
    root=$(cd "$(dirname "$0")/../.." && pwd)
    newest=$(cat "$root/RPMS/newest" 2> /dev/null) || { echo "check-rpm: no RPM yet: run make rpm" >&2; exit 1; }
    work=$(mktemp -d)
    trap 'rm -rf "$work" 2>/dev/null || sudo rm -rf "$work"' EXIT
    git clone -q https://github.com/sailfishos/sdk-harbour-rpmvalidator.git "$work/.validator"
    git -C "$work/.validator" checkout -q "$VALIDATOR_COMMIT"
    (cd "$root" && cp -r --parents "RPMS/$newest" qml tests/qml tests/documents third_party/fonts tools/ci doc/harbour-warnings.md "$work/")
    chmod -R a+rwX "$work"
    set --
    for arg in ${DOCKER_ARGS:-}; do set -- "$@" "$arg"; done
    docker run --rm "$@" -e TARGET -e SDK_IMAGE -v "$work:/home/mersdk/src" -w /home/mersdk/src \
        "$SDK_IMAGE" bash -euc "${SDK_PREPARE:-true}; sh tools/ci/check-rpm.sh --in-sdk"
    exit 0
fi

status=0
fail() {
    echo "FAIL: $1"
    status=1
}

set -- RPMS/"$name"-*.aarch64.rpm
if [ $# -ne 1 ] || [ ! -f "$1" ]; then
    echo "FAIL: want one RPM in RPMS, found: $*"
    exit 1
fi
rpm=$1
echo "== $rpm"
rpm -qp --requires "$rpm" | sed 's/^/  requires: /'

validator_status=0
out=$(cd .validator && ./rpmvalidation.sh -c -g . "../$rpm" 2>&1) || validator_status=$?
echo "$out"
if [ "$validator_status" -ne 0 ] || echo "$out" | grep -q '^ERROR'; then
    fail "rpmvalidator reported errors"
fi
undocumented=$(echo "$out" | sed -n 's/^WARNING //p' | while IFS= read -r warning; do
    grep -qF -- "$warning" doc/harbour-warnings.md || echo "$warning"
done)
[ -z "$undocumented" ] || fail "validator warnings missing from doc/harbour-warnings.md: $undocumented"

work=$(mktemp -d)
(cd "$work" && rpm2cpio "$OLDPWD/$rpm" | cpio -idm --quiet)
bin=$work/usr/bin/$name
nm -D "$bin" | grep -qE ' T main$' || fail "main is not exported: the silica-qt5 booster can't start the app"
if readelf -d "$bin" | grep -E 'RPATH|RUNPATH'; then
    fail "binary carries a library search path"
fi
allowed="libc.so.6 libm.so.6 libgcc_s.so.1 libstdc++.so.6 ld-linux-aarch64.so.1 \
libQt5Core.so.5 libQt5Gui.so.5 libQt5Qml.so.5 libQt5Quick.so.5 libsailfishapp.so.1"
for needed in $(readelf -d "$bin" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p'); do
    case " $allowed " in
        *" $needed "*) echo "  needs $needed" ;;
        *) fail "links $needed, not in the allowed list" ;;
    esac
done
grep -q 'GNU LESSER GENERAL PUBLIC LICENSE' "$work/usr/share/$name/LICENSE" || fail "LGPL text not shipped"
licenses=$work/usr/share/$name/licenses
for part in qmetaobject qttypes Caladea Carlito; do
    grep -q "^== $part " "$licenses/crates.txt" || fail "no notice for $part shipped"
done
grep -q 'Copyright (C) 2018 Olivier Goffart' "$licenses/crates.txt" || fail "Qt binding's copyright line not shipped"
grep -q 'The Rust Standard Library is dual-licensed' "$licenses/crates.txt" || fail "Rust library's notices not shipped"
fonts=$work/usr/share/$name/fonts
for file in third_party/fonts/*/*; do
    cmp "$file" "$fonts/${file#third_party/fonts/}" || fail "$file not shipped as it is"
done
size=$(stat -c %s "$bin")
echo "  binary $size bytes"
[ "$size" -le 73400320 ] || fail "binary is $size bytes, over the 70 MB budget"
tls_align=$(readelf -lW "$bin" | awk '$1 == "TLS" { print $NF }')
[ $((tls_align)) -ge 128 ] || fail "TLS segment alignment is ${tls_align:-missing}, needs 128 (libhybris)"

sb2 -t "$TARGET" -m sdk-install -R zypper --non-interactive in --allow-unsigned-rpm "$rpm"
if sb2 -t "$TARGET" ldd "/usr/bin/$name" | grep 'not found'; then
    fail "unresolved libraries"
fi

qml_check() {
    sb2 -t "$TARGET" env HOME="$PWD/.home" QT_QPA_PLATFORM=minimal \
        dbus-run-session "/usr/bin/$name" --qml-check "$@"
}
data=$PWD/.home/.local/share/io.github.muhnschein/alcedo
mkdir -p "$data"
cp tests/documents/letter.docx .home/replaced.docx
cp -r tests/documents .home/documents
set --
for page in $(cd "/srv/mer/targets/$TARGET" && find "usr/share/$name/qml" -name '*.qml' | sort | sed 's|^|/|'); do
    set -- "$@" "$page"
done
qml_check "$@" || fail "shipped QML does not load on the target"
for test in "$PWD"/tests/qml/tst_*.qml; do
    rm -rf "$data/drafts"
    cp tests/qml/recent.json "$data/"
    rm -rf tests/documents
    cp -r .home/documents tests/documents
    qml_check "$test" || fail "$(basename "$test") fails on the target"
done
for canary in "$PWD"/tests/qml/canary/tst_*.qml; do
    if qml_check "$canary" > /dev/null 2>&1; then
        fail "the QML check passes $(basename "$canary"), which must fail"
    fi
done
rm -rf "$work"
exit $status
