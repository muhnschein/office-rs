#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
: "${SDK_IMAGE:?}" "${TARGET:?}"
root=$(cd "$(dirname "$0")/../.." && pwd)
if [ -z "${SOURCE_DATE_EPOCH:-}" ]; then
    SOURCE_DATE_EPOCH=$(git -C "$root" log -1 --format=%ct 2>/dev/null || true)
fi
if [ -z "$SOURCE_DATE_EPOCH" ]; then
    echo "build-rpm: warning: no git commit and no SOURCE_DATE_EPOCH; package dates are today's" >&2
else
    dirty=$(git -C "$root" status --porcelain 2>/dev/null || true)
    if [ -n "$dirty" ]; then
        echo "build-rpm: warning: uncommitted changes go into the package, so it is no commit's:" >&2
        echo "$dirty" | head -n 10 >&2
    fi
fi
work=$(mktemp -d)
trap 'rm -rf "$work" 2>/dev/null || sudo rm -rf "$work"' EXIT
src=$work/src
mkdir -p "$src"
(cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 cp --parents -t "$src")
sdk=${SDK_CROSS_DIR:-$root/build-sdk-cross}
if [ "$(cat "$sdk/lifted-from" 2>/dev/null)" != "$SDK_IMAGE $TARGET" ]; then
    "$root/tools/ci/lift-sdk.sh" "$SDK_IMAGE" "$TARGET" "$sdk"
fi
"$root/tools/ci/cross-build.sh" "$sdk" "$root/prebuilt"
mkdir -p "$src/prebuilt"
(cd "$root" && python3 tools/third_party_notices.py)
cp -r "$root/prebuilt/harbour-office-rs" "$root/prebuilt/licenses" "$src/prebuilt/"
chmod -R a+rwX "$work"
docker run --rm ${DOCKER_ARGS:-} \
    ${SOURCE_DATE_EPOCH:+-e SOURCE_DATE_EPOCH="$SOURCE_DATE_EPOCH"} \
    -v "$src:/home/mersdk/src" -w /home/mersdk/src "$SDK_IMAGE" \
    bash -euc "${SDK_PREPARE:-true}; ./tools/ci/sdk-build.sh '$TARGET'"
set -- "$src"/RPMS/*.rpm
[ $# -eq 1 ] || { echo "build-rpm: want one RPM, got: $*" >&2; exit 1; }
mkdir -p "$root/RPMS"
cp "$1" "$root/RPMS/"
basename "$1" > "$root/RPMS/newest"
ls -l "$root"/RPMS
