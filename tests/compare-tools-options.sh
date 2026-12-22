#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/input/src" "$work/lib/META-INF/versions/"{11,17,21}
printf '// caf\351' >"$work/input/src/Demo.java"
printf 'base' >"$work/lib/data.txt"
for v in 11 17 21; do
    printf 'version %s' "$v" >"$work/lib/META-INF/versions/$v/data.txt"
done
printf 'Manifest-Version: 1.0\nMulti-Release: true\n\n' >"$work/manifest"
jar cfm "$work/input/data.jar" "$work/manifest" -C "$work/lib" .
javac --release 25 -d "$work/classes" tests/fixtures/ToolsOptionReadProbe.java
jar cfe "$work/app.jar" ToolsOptionReadProbe -C "$work/classes" .
java -jar "$work/app.jar" "$work/input" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/input::/input" "$work/app.jar" -- /input >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsOptionReadProbe'
