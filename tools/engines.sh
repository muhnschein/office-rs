#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
engines=${ENGINES_DIR:-$root/engines}
origin=${ENGINES_ORIGIN:-https://github.com/storytold}

wanted() {
    echo "$1 $2"
    sha256sum < "$0"
    for patch in "$engines/patches/$1"/*.patch; do
        [ ! -f "$patch" ] || sha256sum < "$patch"
    done
}

check_out() {
    name=$1 commit=$2 dir=$engines/src/$1
    if [ "$(cat "$dir/.git/office-rs" 2> /dev/null)" = "$(wanted "$name" "$commit")" ]; then
        return
    fi
    if [ -d "$dir" ] && [ "${ENGINES_DISCARD:-}" != 1 ] && [ -f "$dir/.git/office-rs-tree" ]; then
        if [ "$(tree_of "$dir")" != "$(cat "$dir/.git/office-rs-tree")" ]; then
            echo "engines: $dir has edits of its own; save them as a patch, then run again with ENGINES_DISCARD=1" >&2
            exit 1
        fi
    fi
    echo "engines: $name $commit"
    rm -rf "$dir"
    git init -q "$dir"
    git -C "$dir" fetch -q --depth 1 "$origin/$name" "$commit"
    git -C "$dir" checkout -q --detach FETCH_HEAD
    mark_unpublished "$dir"
    for patch in "$engines/patches/$name"/*.patch; do
        [ ! -f "$patch" ] || git -C "$dir" apply --index "$patch"
    done
    tree_of "$dir" > "$dir/.git/office-rs-tree"
    wanted "$name" "$commit" > "$dir/.git/office-rs"
}

mark_unpublished() {
    git -C "$1" grep -l '^\[package\]$' -- '*Cargo.toml' | while IFS= read -r manifest; do
        grep -q '^publish' "$1/$manifest" || sed -i 's/^\[package\]$/&\npublish = false/' "$1/$manifest"
    done
    git -C "$1" add -A
}

tree_of() {
    git -C "$1" add -A
    git -C "$1" write-tree
}

mkdir -p "$engines/src"
while read -r name commit; do
    check_out "$name" "$commit"
done < "$engines/pins"
