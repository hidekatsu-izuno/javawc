#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe() {
    local release=$1 name=$2
    javac --release "$release" -Xlint:-options -d "$work/classes" "tests/fixtures/$name.java"
    jar cfe "$work/app.jar" "$name" -C "$work/classes" .
    "$java" -jar "$work/app.jar" >"$work/expected"
    "$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $name (Java $version)"
}
probe 8 ByteOutputDispatchProbe
if (( version >= 21 )); then probe 21 ByteOutputVirtualProbe; fi
