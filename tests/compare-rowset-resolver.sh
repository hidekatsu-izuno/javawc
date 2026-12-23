#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/RowSetResolverProbe.java
jar cfe "$work/probe.jar" RowSetResolverProbe -C "$work/classes" .
if (( $# == 0 )); then set -- java; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -jar "$work/probe.jar" >"$work/reference"
    # Only OpenJDK 8 and 11 report NPE for missing resolver state.
    # The guest must always match the corrected results from 17 onward.
    if [[ $version == 8 || $version == 11 ]]; then
        sed -E 's/^initial NullPointerException$/initial 3/; s/^(15|16) java\.lang\.NullPointerException$/\1 java.sql.SQLException/' \
            "$work/reference" >"$work/expected"
    else
        cp "$work/reference" "$work/expected"
    fi
    target/debug/javawc-cli run --java-version "$version" "$work/probe.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS RowSetResolverProbe (Java $version)"
done
