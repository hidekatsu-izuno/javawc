#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probe=JmxRelationWireProbe
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
javac --release 8 -Xlint:-options -d "$work/ref" tests/fixtures/JmxNullPrincipalStream.java
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -jar "$work/app.jar" >"$work/input"
    bad=$("$java" -cp "$work/ref" JmxNullPrincipalStream)
    target/debug/javawc-cli wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    target/debug/javawc-cli run "$work/app.wasm" -- "$(cat "$work/input")" "$bad" >"$work/guest"
    "$java" -jar "$work/app.jar" "$(cat "$work/guest")" "$bad" >"$work/roundtrip"
    echo "PASS $probe (Java $version)"
done
