#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/input/src" "$work/input/out"
touch "$work/input/src/Demo.java" "$work/input/out/Demo.java"
javac --release 25 -d "$work/classes" tests/fixtures/ToolsFileIdentityProbe.java
jar cfe "$work/app.jar" ToolsFileIdentityProbe -C "$work/classes" .
java -jar "$work/app.jar" "$work/input" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/input::/input" "$work/app.jar" -- /input >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsFileIdentityProbe'
