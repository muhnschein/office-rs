#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
nightly="nightly-2026-12-28"
cargo_fuzz=0.13.2

usage() {
    echo "Usage: fuzz.sh <seconds> [<target>...]" >&2
    exit 2
}

fuzz() {
    command=$1
    shift
    cargo "+$nightly" fuzz "$command" -O -s none "$@"
}

try_target() {
    target=$1 most=$2 corpus=fuzz/corpus/$1 seeds=fuzz/seeds/$1
    mkdir -p "$corpus" "$seeds"
    fuzz run "$target" "$corpus" "$seeds" -- -max_total_time="$seconds" -max_len="$most" \
        -timeout=120 -rss_limit_mb=2048 &&
        fuzz cmin "$target" "$corpus" -- -max_len="$most" -rss_limit_mb=2048
}

part_of() {
    document=$1 inside=$2
    [[ -z "$inside" ]] || unzip -p "$document" "$inside"
    printf '\0'
}

save_seed() {
    kind=$1 document=$2 main=$3 second=$4 styles=$5 strings=$6 chart=$7
    printf '%s' "$kind"
    for change in 's/^//' 's/^//' 's/>\([[:alnum:]]\)/>X\1/'; do
        part_of "$document" "$main" | sed "$change"
        part_of "$document" "$second" | sed "$change"
        part_of "$document" "$styles"
        part_of "$document" "$strings" | sed "$change"
        printf '%s' "$chart" | sed "$change"
        printf '\0'
        printf '\0'
    done
}

seeds() {
    mkdir -p fuzz/seeds/open fuzz/seeds/save
    cp tests/documents/* fuzz/seeds/open/
    save_seed 0 tests/documents/pictures.docx word/document.xml "" "" "" "" > fuzz/seeds/save/pictures
    save_seed 1 tests/documents/budget.xlsx xl/workbook.xml xl/worksheets/sheet1.xml xl/styles.xml "" \
        "<chartSpace><ser><val><ref><f>A!A1</f></ref></val></ser></chartSpace>" \
        > fuzz/seeds/save/budget
    save_seed 2 tests/documents/talk.pptx ppt/presentation.xml ppt/slides/slide1.xml "" "" "" > fuzz/seeds/save/talk
    for document in tests/documents/*; do
        [[ "$(wc -c < "$document")" -gt "$save_most" ]] || cp "$document" fuzz/seeds/save/
    done
}

save_most=40000
[[ $# -ge 1 ]] || usage
seconds=$1
shift
case "$seconds" in
    "" | *[!0-9]*) usage ;;
    *) ;;
esac
cd "$(dirname "$0")/../.."
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_STRIP=none
rustup toolchain install "$nightly" --profile minimal
cargo "+$nightly" install --locked "cargo-fuzz@$cargo_fuzz"
seeds
ulimit -s 32768
status=0
if [[ $# -eq 0 ]]; then
    for target in $(cargo "+$nightly" fuzz list); do set -- "$@" "$target"; done
fi
[[ $# -gt 0 ]] || { echo "fuzz.sh: no target to run" >&2; exit 1; }
for target in "$@"; do
    echo "== $target"
    case "$target" in
        open) most=1048576 ;;
        save) most=$save_most ;;
        *) most=262144 ;;
    esac
    try_target "$target" "$most" || status=1
done
exit "$status"
