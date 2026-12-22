#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/input/dir=one/sample" "$work/lib/sample"
printf 'from directory' >"$work/input/dir=one/sample/info.txt"
printf 'from archive' >"$work/lib/sample/info.txt"
printf 'archive only' >"$work/lib/sample/jar.txt"
jar cf "$work/input/library.jar" -C "$work/lib" .
javac --release 25 -d "$work/classes" tests/fixtures/ToolsPatchProbe.java
jar cfe "$work/app.jar" ToolsPatchProbe -C "$work/classes" .
java -jar "$work/app.jar" "$work/input" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/input::/input" "$work/app.jar" -- /input >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsPatchProbe'
