#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 17 -d "$work/classes" tests/fixtures/ToolsContainsProbe.java
jar cfe "$work/app.jar" ToolsContainsProbe -C "$work/classes" .
java -jar "$work/app.jar" >"$work/expected"
target/debug/javawc-cli run --java-version 25 "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsContainsProbe'
