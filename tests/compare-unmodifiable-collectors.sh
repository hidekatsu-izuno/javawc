#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
if (( release < 10 )); then echo "SKIP UnmodifiableCollectorsProbe (requires Java 10)"; exit 0; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 10 -Xlint:-options -d "$work/classes" tests/fixtures/UnmodifiableCollectorsProbe.java
jar cfe "$work/probe.jar" UnmodifiableCollectorsProbe -C "$work/classes" .
"$java" -jar "$work/probe.jar" >"$work/expected"
"$cli" compile --java-version "$release" "$work/probe.jar" -o "$work/probe.wasm"
mv "$work/probe.jar" "$work/original.jar"
"$cli" run "$work/probe.wasm" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS UnmodifiableCollectorsProbe (Java $release)"
