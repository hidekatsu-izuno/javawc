#!/usr/bin/env bash
# Reference classpath needs opentelemetry-{api,common,context} 1.68.0.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
cp=${JAVAWC_OTEL_CLASSPATH:?Set JAVAWC_OTEL_CLASSPATH to the reference jars}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for src in tests/fixtures/otel/*Probe.java; do
    probe=$(basename "$src" .java)
    javac --release 8 -Xlint:-options -cp "$cp" -d "$work/$probe" "$src"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    "$java" -cp "$work/app.jar:$cp" "$probe" >"$work/reference"
    "$cli" compile --enable-opentelemetry --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $probe (Java $release)"
done
