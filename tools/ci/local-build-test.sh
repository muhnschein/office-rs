#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -u
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
status=0

result() {
    why=$1 got=$2 want=$3
    if [ "$got" = "$want" ]; then
        echo "ok   $why"
    else
        echo "FAIL $why: got $got, wanted $want" >&2
        status=1
    fi
}

mkdir "$work/bin"
cat > "$work/bin/docker" <<'STUB'
#!/bin/sh
[ "$1" = run ] || exit 1
while [ "$1" != -v ]; do shift; done
ls "${2%%:*}/RPMS" > "$CHECKED"
STUB
cat > "$work/bin/git" <<'STUB'
#!/bin/sh
[ "$1" != clone ] || mkdir -p "$4"
STUB
cat > "$work/bin/apt-get" <<'STUB'
#!/bin/sh
echo "$@" >> "$INSTALLED"
STUB
cp "$work/bin/apt-get" "$work/bin/sudo"
chmod +x "$work"/bin/*
export CHECKED="$work/checked" INSTALLED="$work/installed"

lift() {
    dir=$1
    PATH="$work/bin:$PATH" "$root/tools/ci/lift-sdk.sh" image target "$dir" > /dev/null 2>&1
}

mkdir "$work/own-sdk"
echo mine > "$work/own-sdk/setup"
lift "$work/own-sdk"
result "someone's own SDK directory survives a failed lift" "$(cat "$work/own-sdk/setup" 2>&1)" mine

mkdir "$work/lifted"
echo "old target" > "$work/lifted/lifted-from"
echo stale > "$work/lifted/stale"
lift "$work/lifted"
result "an SDK lifted earlier is replaced" "$(ls "$work/lifted/stale" 2> /dev/null)" ""
result "a lift that broke off can be started again" "$(cat "$work/lifted/lifted-from")" unfinished
echo "image target" > "$work/lifted/lifted-from"
echo ready > "$work/lifted/ready"
lift "$work/lifted"
result "the right SDK is not lifted again" "$? $(cat "$work/lifted/ready" 2> /dev/null)" "0 ready"

tree=$work/tree
mkdir -p "$tree/tools/ci" "$tree/tests/qml" "$tree/tests/documents" "$tree/third_party/fonts" "$tree/qml" "$tree/doc" "$tree/RPMS"
cp "$root/tools/ci/check-rpm.sh" "$tree/tools/ci/"
touch "$tree/doc/harbour-warnings.md" "$tree/RPMS/harbour-alcedo-0.1.0-1.aarch64.rpm" \
    "$tree/RPMS/harbour-alcedo-0.2.0-1.aarch64.rpm"
echo harbour-alcedo-0.1.0-1.aarch64.rpm > "$tree/RPMS/newest"
PATH="$work/bin:$PATH" SDK_IMAGE=image TARGET=target "$tree/tools/ci/check-rpm.sh" > /dev/null
result "only the RPM built last is checked" "$(cat "$CHECKED")" harbour-alcedo-0.1.0-1.aarch64.rpm

mkdir "$work/no-rustup"
cp "$work/bin/sudo" "$work/no-rustup/"
ln -s "$(command -v dirname)" "$work/no-rustup/dirname"
said=$(PATH="$work/no-rustup" "$root/tools/ci/install-host-deps.sh" 2>&1 | grep -c 'rustup is missing')
result "a host without rustup is told so" "$said" 1
result "nothing is installed before that" "$(cat "$INSTALLED" 2> /dev/null)" ""

exit $status
