#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$root"/translations/*.ts "$work/"
(cd "$root" && ${LUPDATE:?} qml -ts "$work"/*.ts)
status=0
for catalogue in "$root"/translations/*.ts; do
    copy=$work/$(basename "$catalogue")
    if ! diff -u "$catalogue" "$copy"; then
        echo "translations-check: $(basename "$catalogue") out of date: run make translations" >&2
        status=1
    fi
    if ! out=$("${LRELEASE:?}" -idbased -silent "$copy" -qm "${copy%.ts}.qm" 2>&1) || [ -n "$out" ]; then
        echo "translations-check: $(basename "$catalogue"): $out" >&2
        status=1
    fi
done
exit "$status"
