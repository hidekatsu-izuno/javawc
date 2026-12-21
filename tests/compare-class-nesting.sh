#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 25 -g -d "$work/classes" tests/fixtures/ClassNestingProbe.java
cp "$work/classes/"'ClassNestingProbe$1Local.class' "$work/classes/local.bin"
cp "$work/classes/"'ClassNestingProbe$1.class' "$work/classes/anonymous.bin"
jar cfe "$work/app.jar" ClassNestingProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/ref"
"$cli" compile --java-version 25 "$work/app.jar" -o "$work/app.wasm"
"$cli" run --allow-dir "" "$work/app.wasm" >"$work/actual"
diff -u "$work/ref" "$work/actual"
echo "PASS ClassNestingProbe"
