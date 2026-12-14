#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -Xlint:-options -d "$work/classes" tests/fixtures/HttpPublisherFactoriesProbe.java
jar cfe "$work/app.jar" HttpPublisherFactoriesProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/ref"
"$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/saved.jar"
"$cli" run "$work/app.wasm" >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS HttpPublisherFactoriesProbe (Java $version)"
