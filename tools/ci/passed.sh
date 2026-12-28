#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
echo "${NEEDS:?}" | jq -e --arg may_skip "${MAY_SKIP-}" '
    ($may_skip | split(" ")) as $free
    | to_entries
    | map(select(.value.result != "success" and (.value.result != "skipped" or (.key as $k | $free | index($k) | not))))
    | if length == 0 then "all passed" else (map("\(.key): \(.value.result)") | join("\n") | halt_error(1)) end'
