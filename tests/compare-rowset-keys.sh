#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probe=RowSetKeysProbe
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/$probe.jar" "$probe" -C "$work/classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -jar "$work/$probe.jar" >"$work/expected"
    "$cli" wasm --java-version "$version" "$work/$probe.jar" -o "$work/$probe.wasm"
    "$cli" run "$work/$probe.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    # Verify the documented difference without masking failures in the
    # ordinary cases or accepting a partially overwritten key array.
    "$cli" run "$work/$probe.wasm" -- invalid >"$work/invalid"
    sed '/^output /a\
[1, 4] java.sql.SQLException [3, 1]\
[0] java.sql.SQLException [3, 1]\
[-1] java.sql.SQLException [3, 1]' "$work/expected" >"$work/retained"
    diff -u "$work/retained" "$work/invalid"
    echo "PASS $probe (Java $version)"
done
