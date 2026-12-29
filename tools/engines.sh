#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
engines=${ENGINES_DIR:-$root/engines}
origin=${ENGINES_ORIGIN:-https://github.com/storytold}

wanted() {
    name=$1 commit=$2
    echo "$name $commit"
    sha256sum < "$0"
    for patch in "$engines/patches/$name"/*.patch; do
        [ ! -f "$patch" ] || sha256sum < "$patch"
    done
}

check_out() {
    name=$1 commit=$2 dir=$engines/src/$1
    if [ "$(cat "$dir/.git/office-rs" 2> /dev/null)" = "$(wanted "$name" "$commit")" ]; then
        return
    fi
    if [ "${ENGINES_DISCARD:-}" != 1 ] && edited "$dir"; then
        echo "engines: $dir has edits of its own, or git cannot read it; save them as a patch, then run again with ENGINES_DISCARD=1" >&2
        exit 1
    fi
    echo "engines: $name $commit"
    rm -rf "$dir"
    git init -q "$dir"
    git -C "$dir" fetch -q --depth 1 "$origin/$name" "$commit"
    git -C "$dir" checkout -q --detach FETCH_HEAD
    mark_unpublished "$dir"
    tree_of "$dir" > "$dir/.git/office-rs-tree"
    for patch in "$engines/patches/$name"/*.patch; do
        [ -f "$patch" ] || continue
        git -C "$dir" apply --index "$patch"
        tree_of "$dir" > "$dir/.git/office-rs-tree"
    done
    wanted "$name" "$commit" > "$dir/.git/office-rs"
}

mark_unpublished() {
    checkout=$1
    git -C "$checkout" grep -l '^\[package\]$' -- '*Cargo.toml' | while IFS= read -r manifest; do
        manifest=$checkout/$manifest
        grep -q '^publish' "$manifest" || sed -i 's/^\[package\]$/&\npublish = false/' "$manifest"
    done
    git -C "$checkout" add -A
}

edited() {
    checkout=$1
    [ -f "$checkout/.git/office-rs-tree" ] || return 1
    now=$(tree_of "$checkout") || return 0
    [ "$now" != "$(cat "$checkout/.git/office-rs-tree")" ]
}

tree_of() {
    checkout=$1 staged=$1/.git/office-rs-index
    cp "$checkout/.git/index" "$staged" &&
        GIT_INDEX_FILE=$staged git -C "$checkout" add -A &&
        GIT_INDEX_FILE=$staged git -C "$checkout" write-tree &&
        rm "$staged"
}

mkdir -p "$engines/src"
while read -r name commit; do
    check_out "$name" "$commit"
done < "$engines/pins"
