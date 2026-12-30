#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -u
root=$(cd "$(dirname "$0")/.." && pwd)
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

as_someone() {
    git -C "$work/origin/engine" -c user.name=someone -c user.email=someone@example.org "$@"
}

fetch() {
    ENGINES_DIR=$work/engines ENGINES_ORIGIN=$work/origin "$root/tools/engines.sh" 2>&1
}

git init -q "$work/origin/engine"
git -C "$work/origin/engine" config uploadpack.allowAnySHA1InWant true
printf '[package]\nname = "engine"\n' > "$work/origin/engine/Cargo.toml"
printf '[package]\nname = "tool"\npublish = false\n' > "$work/origin/engine/tool-Cargo.toml"
echo one > "$work/origin/engine/text"
as_someone add -A
as_someone commit -q -m first
commit=$(as_someone rev-parse HEAD)
mkdir -p "$work/engines/patches/engine"
echo "engine $commit" > "$work/engines/pins"
checkout=$work/engines/src/engine

result "the pinned commit is checked out" "$(fetch)" "engines: engine $commit"
result "its files are there" "$(cat "$checkout/text")" one
result "a crate without a publish key gets one" "$(grep -c '^publish = false' "$checkout/Cargo.toml")" 1
result "a crate with one keeps just that" "$(grep -c '^publish = false' "$checkout/tool-Cargo.toml")" 1
result "a second run does nothing" "$(fetch)" ""

echo two > "$checkout/text"
echo new > "$checkout/added"
result "an engine edited by hand stays as it is" "$(fetch)$(cat "$checkout/text")" two
touch "$work/engines/patches/engine/0000-empty.patch"
fetch > /dev/null
result "a new patch does not throw edits away" "$? $(cat "$checkout/text")" "1 two"
rm "$work/engines/patches/engine/0000-empty.patch"
git -C "$checkout" add -N .
git -C "$checkout" diff > "$work/engines/patches/engine/0001-two.patch"
result "edits can be saved after a refusal" "$(grep -c '^+two$\|^+new$' "$work/engines/patches/engine/0001-two.patch")" 2
fetch > /dev/null
result "a saved patch does not throw edits away either" "$? $(cat "$checkout/text")" "1 two"
echo three > "$checkout/text"
ENGINES_DISCARD=1 fetch > /dev/null
result "a patch is applied to a fresh checkout" "$? $(cat "$checkout/text" "$checkout/added")" "0 two
new"
result "a saved patch leaves no edits" "$(git -C "$checkout" diff)" ""

sed 's/^-one$/-gone/' "$work/engines/patches/engine/0001-two.patch" > "$work/engines/patches/engine/0002-stale.patch"
fetch > /dev/null
code=$?
result "a patch that does not fit stops the run" "$([ "$code" -ne 0 ] && echo stopped)" stopped
echo mended > "$checkout/text"
fetch > /dev/null
result "edits made after that are kept" "$? $(cat "$checkout/text")" "1 mended"
echo two > "$checkout/text"
rm "$work/engines/patches/engine/0002-stale.patch"
echo unseen > "$checkout/text"
git init -q "$checkout/unborn"
ENGINES_DIR=$work/engines ENGINES_ORIGIN=$work/origin bash --posix "$root/tools/engines.sh" > /dev/null 2>&1
result "edits git cannot look at are kept" "$? $(cat "$checkout/text")" "1 unseen"
rm -r "$checkout/unborn"
echo two > "$checkout/text"
fetch > /dev/null
result "the run after that starts over" "$? $(cat "$checkout/text")" "0 two"

exit $status
