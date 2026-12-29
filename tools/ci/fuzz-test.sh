#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -u
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
status=0

result() {
    why=$1 got=$2 want=$3
    if [ "$got" = "$want" ]; then
        echo "ok   $why"
    else
        echo "FAIL $why: got '$got', wanted '$want'" >&2
        status=1
    fi
}

tree=$work/tree
mkdir -p "$tree/tools/ci" "$tree/tests" "$work/bin"
cp "$here/fuzz.sh" "$tree/tools/ci/"
cp -r "$here/../../tests/documents" "$tree/tests/"
cat > "$work/bin/rustup" <<'STUB'
#!/bin/sh
echo installed >> "$CALLS"
STUB
cat > "$work/bin/cargo" <<'STUB'
#!/bin/sh
[ "$2 $3" != "fuzz list" ] || printf "$TARGETS"
[ "$2" != fuzz ] || echo "$3 $7" >> "$CALLS"
[ "$3 $7" != "run broken" ]
STUB
chmod +x "$work"/bin/*
export CALLS="$work/calls" TARGETS="broken\nopen\nother\n"

fuzzed() {
    : > "$CALLS"
    PATH="$work/bin:$PATH" "$tree/tools/ci/fuzz.sh" "$@" > /dev/null 2>&1
    echo "exit $?" >> "$CALLS"
    grep -v 'list\|installed' "$CALLS" | tr '\n' ' '
}

refused() {
    why=$1
    shift
    result "refuses $why" "$(fuzzed "$@")$(grep -c installed "$CALLS")" "exit 2 0"
}

refused "no arguments"
refused "a time that is no number" soon
refused "an empty time" ""
result "a target that breaks fails the run, the others still run" "$(fuzzed 1)" \
    "run broken run open cmin open run other cmin other exit 1 "
result "only the named targets run, and pass" "$(fuzzed 1 other open)" \
    "run other cmin other run open cmin open exit 0 "
TARGETS=""
result "a run without any target fails" "$(fuzzed 1)" "exit 1 "
result "every test document is a seed for opening" \
    "$(diff -r "$tree/tests/documents" "$tree/fuzz/seeds/open" 2>&1)" ""
most=$(sed -n 's/^save_most=//p' "$here/fuzz.sh")
result "every seed for saving fits the longest input" \
    "$(find "$tree/fuzz/seeds/save" -type f -size "+${most}c")" ""
for name in pictures budget talk; do
    seed=$tree/fuzz/seeds/save/$name
    result "$name has three packages of five parts" "$(tr -dc '\0' < "$seed" | wc -c)" 15
    first=$(tr '\n\0' ' \n' < "$seed" | sed -n 1,5p | sed '1s/^.//' | cksum)
    second=$(tr '\n\0' ' \n' < "$seed" | sed -n 6,10p | cksum)
    third=$(tr '\n\0' ' \n' < "$seed" | sed -n 11,15p | cksum)
    result "$name reopens unchanged" "$second" "$first"
    result "$name has an edit" "$([ "$third" != "$second" ] && echo yes)" yes
done

exit "$status"
