#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 25 -d "$work/classes" tests/fixtures/UnsafeForeignProbe.java
jar cfe "$work/foreign.jar" UnsafeForeignProbe -C "$work/classes" .
java -XX:-UsePerfData --enable-native-access=ALL-UNNAMED -jar "$work/foreign.jar" >"$work/expected"
"$cli" run --java-version 25 "$work/foreign.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS UnsafeForeignProbe (Java 25)"
