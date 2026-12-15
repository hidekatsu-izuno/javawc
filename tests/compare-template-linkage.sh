#!/usr/bin/env bash
# Run through tools/low-load with a JDK 21 reference.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
java=${JAVAWC_REFERENCE_JAVA:-java}
javac=${JAVAWC_REFERENCE_JAVAC:-$(dirname "$(command -v "$java")")/javac}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for probe in FormatHandleProbe TemplateLinkageProbe; do
    "$javac" --enable-preview --release 21 -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/probe.jar" "$probe" -C "$work/$probe" .
    "$java" --enable-preview -jar "$work/probe.jar" >"$work/reference"
    "$cli" compile --java-version 21 --enable-preview "$work/probe.jar" -o "$work/probe.wasm"
    "$cli" run "$work/probe.wasm" >"$work/wasm"
    diff -u "$work/reference" "$work/wasm"
    "$cli" run --java-version 21 --enable-preview "$work/probe.jar" >"$work/archive"
    diff -u "$work/reference" "$work/archive"
    echo "PASS $probe (Java 21)"
done
"$java" --enable-preview -jar "$work/probe.jar" bench | cut -d' ' -f1,2 >"$work/expected"
"$cli" run "$work/probe.wasm" -- bench | cut -d' ' -f1,2 >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS repeated template results (Java 21)"
