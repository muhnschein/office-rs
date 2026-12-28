#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -u
script=$(cd "$(dirname "$0")" && pwd)/passed.sh
status=0
cases=0

says() {
    want=$1 why=$2 may_skip=$3 needs=$4
    cases=$((cases + 1))
    got=fail
    NEEDS=$needs MAY_SKIP=$may_skip "$script" > /dev/null 2>&1 && got=pass
    if [ "$got" = "$want" ]; then
        echo "ok   $why"
    else
        echo "FAIL $why: got $got, wanted $want" >&2
        status=1
    fi
}

says pass "every job green" "" '{"a":{"result":"success"},"b":{"result":"success"}}'
says fail "one job red" "" '{"a":{"result":"success"},"b":{"result":"failure"}}'
says fail "one job cancelled" "b" '{"a":{"result":"success"},"b":{"result":"cancelled"}}'
says fail "a job skipped without leave" "" '{"a":{"result":"success"},"b":{"result":"skipped"}}'
says pass "a job skipped with leave" "b c" '{"a":{"result":"success"},"b":{"result":"skipped"}}'
says fail "a red job with leave to skip" "b" '{"a":{"result":"success"},"b":{"result":"failure"}}'
says fail "the changes job red, all others skipped" "" '{"changes":{"result":"failure"},"b":{"result":"skipped"}}'
says fail "no jobs given" "" ''

echo "$cases cases"
exit "$status"
