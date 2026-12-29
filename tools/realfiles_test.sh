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

mkdir "$work/bin" "$work/web"
cat > "$work/bin/curl" <<'STUB'
#!/bin/sh
echo asked >> "$ASKED"
while [ "$1" != --output ]; do shift; done
[ -e "$3" ] || exit 22
cp "$3" "$2"
STUB
chmod +x "$work/bin/curl"
export ASKED="$work/asked"

entry() {
    name=$1 text=$2
    sum=$(printf '%s' "$text" | sha256sum | cut -d ' ' -f 1)
    printf '%s\tshown\t%s\tMIT\t%s\ttext\n' "$name" "$sum" "$work/web/$name"
}

fetch() {
    dir=$1
    : > "$ASKED"
    PATH="$work/bin:$PATH" REALFILES_MANIFEST="$work/manifest" "$root/tools/realfiles.sh" "$work/$dir" 2>&1
}

printf good > "$work/web/good.docx"
printf good > "$work/web/last.docx"
{ entry good.docx good; entry last.docx good; } > "$work/manifest"
result "every file is fetched" "$(fetch whole)" "realfiles: 2 of 2 files in $work/whole"
result "a file is what the web has" "$(cat "$work/whole/last.docx")" good
fetch whole > /dev/null
result "files that are there are not fetched again" "$(wc -l < "$ASKED")" 0
printf spoilt > "$work/whole/good.docx"
fetch whole > /dev/null
result "a spoilt file is fetched again" "$(cat "$work/whole/good.docx") $(wc -l < "$ASKED")" "good 1"

printf changed > "$work/web/changed.docx"
{ entry changed.docx good; entry good.docx good; } > "$work/manifest"
said=$(fetch wrong)
result "a wrong checksum fails the run" "$?" 1
result "a wrong checksum is named" "$(echo "$said" | grep -c 'changed.docx: wrong checksum')" 1
result "a wrong file is not kept, the rest is" "$(ls "$work/wrong")" good.docx

{ entry gone.docx good; entry good.docx good; } > "$work/manifest"
said=$(fetch absent)
result "a missing file fails the run" "$?" 1
result "a missing file is named" "$(echo "$said" | grep -c 'gone.docx: could not be fetched')" 1
result "the files after it are still fetched" "$(ls "$work/absent")" good.docx

: > "$work/manifest"
fetch none > /dev/null
result "an empty manifest is an error" "$?" 1

exit $status
