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
mkdir -p fuzz/seeds/open
cp tests/documents/* fuzz/seeds/open/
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
        *) most=262144 ;;
    esac
    try_target "$target" "$most" || status=1
done
exit "$status"
