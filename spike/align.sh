#!/bin/sh
set -eu
dir=$1
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$dir"
dir=$(cd "$dir" && pwd)
git clone -q https://github.com/storytold/craft-libs "$dir/craft-libs"
git -C "$dir/craft-libs" checkout -q d525cf04982a102cd219b437c96f4823b831d436
git clone -q https://github.com/storytold/deckcraft "$dir/deckcraft"
git -C "$dir/deckcraft" checkout -q 4daa5f9d6bddae84be5801a2f7ee5b58aa0d57c5
git -C "$dir/deckcraft" apply "$here/deckcraft-d525cf0.patch"
cp -r "$here" "$dir/spike"
python3 "$here/align.py" "$dir"
cd "$dir/spike"
cargo +stable update -w
