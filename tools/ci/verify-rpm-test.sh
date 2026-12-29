#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -u
tools=$(cd "$(dirname "$0")/.." && pwd)
status=0
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

run() {
    script=$1
    shift
    got=$(sh "$tools/$script" "$@" 2>&1 > /dev/null)
    code=$?
}
verdict() {
    outcome=$1 name=$2
    if [ "$outcome" = ok ]; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $code, printed:" >&2
        printf '%s\n' "$got" >&2
        status=1
    fi
}
fails_with() {
    label=$1 want=$2
    shift 2
    run "$@"
    if [ "$code" -eq 3 ] && printf '%s\n' "$got" | grep -qF -- "$want"; then
        verdict ok "$label"
    else
        verdict fail "$label"
    fi
}
prints_usage() {
    label=$1 first=$2 script=$3
    shift 3
    run "$script" "$@"
    if [ "$code" -eq 3 ] && [ "$(printf '%s\n' "$got" | head -n 1)" = "$first" ] &&
        printf '%s\n' "$got" | grep -q -- '--ref <ref> .*commit' &&
        ! printf '%s\n' "$got" | grep -qF '$'; then
        verdict ok "$label"
    else
        verdict fail "$label"
    fi
}
verify_usage() {
    label=$1
    shift
    prints_usage "$label" "usage: tools/verify-rpm.sh (--ref <ref> | --rebuilt <dir>) <rpm>..." verify-rpm.sh "$@"
}
rebuild_usage() {
    label=$1
    shift
    prints_usage "$label" "usage: tools/rebuild-rpm.sh --ref <ref> <dir>" rebuild-rpm.sh "$@"
}

: > "$tmp/copy.rpm"
mkdir "$tmp/empty"

verify_usage "verify --help prints usage" --help
verify_usage "verify without arguments prints usage"
verify_usage "verify --ref without RPMs prints usage" --ref main
verify_usage "verify --ref without value prints usage" --ref
verify_usage "verify --rebuilt without value prints usage" --rebuilt
verify_usage "verify with both sources prints usage" --ref main --rebuilt "$tmp" "$tmp/copy.rpm"
verify_usage "verify without a source prints usage" "$tmp/copy.rpm"
fails_with "verify --rebuilt names a missing folder" "no such folder: $tmp/none" \
    verify-rpm.sh --rebuilt "$tmp/none" "$tmp/copy.rpm"
fails_with "verify --rebuilt refuses a folder without RPMs" "no RPMs in $tmp/empty" \
    verify-rpm.sh --rebuilt "$tmp/empty" "$tmp/copy.rpm"

rebuild_usage "rebuild --help prints usage" --help
rebuild_usage "rebuild without arguments prints usage"
rebuild_usage "rebuild --ref without folder prints usage" --ref main
rebuild_usage "rebuild --ref without value prints usage" --ref
rebuild_usage "rebuild without --ref prints usage" "$tmp/a"
rebuild_usage "rebuild with two folders prints usage" --ref main "$tmp/a" "$tmp/b"
mkdir "$tmp/full"
: > "$tmp/full/old.rpm"
fails_with "rebuild refuses a folder with something in it" "$tmp/full is not empty" \
    rebuild-rpm.sh --ref main "$tmp/full"

mkdir "$tmp/bin" "$tmp/rebuilt" "$tmp/work"
cat > "$tmp/bin/rpm" <<'STUB'
#!/bin/sh
for file in "$@"; do :; done
case "$*" in
    *NAME}.*) grep '^name ' "$file" ;;
    *FILEMODES*) grep '^files ' "$file" ;;
    *--scripts*) grep '^scripts ' "$file" ;;
    *REQUIRENAME*REQUIREFLAGS*) grep '^requires ' "$file" ;;
    *RECOMMENDNAME*) grep '^recommends ' "$file" ;;
    *) ;;
esac
STUB
cat > "$tmp/bin/rpm2cpio" <<'STUB'
#!/bin/sh
grep '^payload ' "$1"
STUB
cat > "$tmp/bin/cpio" <<'STUB'
#!/bin/sh
cat > payload
STUB
cat > "$tmp/bin/docker" <<'STUB'
#!/bin/sh
[ "$1" = run ] || exit 0
[ -z "${NO_IMAGE:-}" ] || exit 125
while [ "$1" != -v ]; do shift; done
dir=${2%%:*}
for command in "$@"; do :; done
sh -c "$(echo "$command" | sed "s#/cmp/#$dir/#g")"
STUB
chmod +x "$tmp"/bin/*

package() {
    file=$1 name=$2 change=${3:-}
    {
        printf 'name %s\nfiles 0755\npayload binary\nscripts none\nrequires qt 0\nrecommends none\nbuilt monday\n' "$name"
    } | sed "$change" > "$tmp/$file"
}
judged() {
    why=$1 want=$2 last=$3
    shift 3
    got=$(cd "$tmp" && PATH="$tmp/bin:$PATH" REBUILD_WORKDIR="$tmp/work" \
        sh "$tools/verify-rpm.sh" --rebuilt rebuilt "$@" 2>&1)
    code=$?
    if [ "$code" -eq "$want" ] && printf '%s\n' "$got" | tail -n 1 | grep -q "$last"; then
        verdict ok "$why"
    else
        verdict fail "$why"
    fi
}

package rebuilt/app.rpm app
package same.rpm app
package later.rpm app s/monday/tuesday/
package other.rpm other
package named.txt app
judged "the same file is verified" 0 '^VERIFIED: the build in rebuilt ' same.rpm
judged "another build time alone is not called different" 1 '^SAME FILES' later.rpm
for part in 's/binary/changed/' 's/0755/4755/' 's/scripts none/scripts evil/' 's/requires qt/requires evil/' 's/qt 0/qt 512/' 's/recommends none/recommends more/'; do
    package changed.rpm app "$part"
    judged "a package changed by $part is different" 2 '^DIFFERENT' changed.rpm
done
judged "a package the rebuild did not make is different" 2 '^DIFFERENT' other.rpm
judged "the worst of several decides" 2 '^DIFFERENT' same.rpm changed.rpm later.rpm
judged "a file that is no package can't be checked" 3 "couldn't compare" copy.rpm same.rpm
judged "a file not named .rpm is refused, not left out" 3 'does not end in .rpm' same.rpm named.txt
export NO_IMAGE=1
judged "a comparison that never ran can't be checked" 3 "couldn't compare" same.rpm

exit "$status"
