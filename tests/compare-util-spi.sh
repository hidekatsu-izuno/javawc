#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/classes/META-INF/services"
echo UtilSpiProbe >"$work/classes/META-INF/services/java.util.spi.ToolProvider"
javac --release 21 -d "$work/classes" tests/fixtures/UtilSpiProbe.java
jar cfe "$work/app.jar" UtilSpiProbe -C "$work/classes" .
java -jar "$work/app.jar" >"$work/expected"
target/debug/javawc-cli run --java-version 25 "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS UtilSpiProbe'
