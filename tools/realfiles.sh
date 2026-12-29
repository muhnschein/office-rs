#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
[ $# -eq 1 ] || { echo "usage: $0 DIRECTORY" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
manifest=${REALFILES_MANIFEST:-$root/tests/realfiles/manifest.tsv}
files=$1
tab=$(printf '\t')
mkdir -p "$files"

is_right() {
    file=$1 sum=$2
    echo "$sum  $file" | sha256sum --check --status 2> /dev/null
}

fetch() {
    name=$1 sum=$2 url=$3
    part=$files/$name.part
    is_right "$files/$name" "$sum" && return 0
    if ! curl --fail --silent --show-error --location --retry 3 --output "$part" "$url"; then
        echo "realfiles: $name: could not be fetched from $url" >&2
    elif ! is_right "$part" "$sum"; then
        echo "realfiles: $name: wrong checksum, not kept" >&2
    else
        mv "$part" "$files/$name"
        return 0
    fi
    rm -f "$part" "$files/$name"
    return 1
}

count=0 missing=0
while IFS=$tab read -r name _ sum _ url _; do
    count=$((count + 1))
    fetch "$name" "$sum" "$url" || missing=$((missing + 1))
done < "$manifest"
[ "$count" -gt 0 ] || { echo "realfiles: $manifest names no file" >&2; exit 1; }
echo "realfiles: $((count - missing)) of $count files in $files"
[ "$missing" -eq 0 ]
