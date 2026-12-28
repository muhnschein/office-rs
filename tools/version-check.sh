#!/bin/sh
# SPDX-License-Identifier: LGPL-2.1-or-later
set -eu
cd "$(dirname "$0")/.."
cargo=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
rpm=$(sed -n 's/^Version: *//p' rpm/harbour-office-rs.spec)
sonar=$(sed -n 's/^sonar.projectVersion=//p' sonar-project.properties)
if [ -z "$cargo" ] || [ "$cargo" != "$rpm" ] || [ "$cargo" != "$sonar" ]; then
    echo "version-check: Cargo.toml $cargo, spec $rpm, sonar-project.properties $sonar" >&2
    exit 1
fi
