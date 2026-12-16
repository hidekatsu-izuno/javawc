#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/BeanAnnotationsProbe.java
jar cfe "$work/app.jar" BeanAnnotationsProbe -C "$work/classes" .
java -Djava.awt.headless=true -jar "$work/app.jar" > "$work/ref"
target/debug/javawc-cli compile --java-version 25 "$work/app.jar" -o "$work/app.wasm"
target/debug/javawc-cli run "$work/app.wasm" > "$work/out"
diff -u "$work/ref" "$work/out"
echo 'PASS Bean annotations'
