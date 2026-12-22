#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for probe in BeanInfoProbe BeanInfoStopProbe BeanIndexedPropertyProbe BeanDiscoveryScopeProbe \
    BeanEventsProbe BeanInheritedProbe BeanAdditionalProbe; do
    javac --release 17 -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    java -jar "$work/app.jar" > "$work/expected"
    target/debug/javawc-cli compile --java-version 25 "$work/app.jar" -o "$work/app.wasm"
    printf '%s Wasm %s bytes\n' "$probe" "$(wc -c < "$work/app.wasm")"
    target/debug/javawc-cli run "$work/app.wasm" > "$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe"
done
