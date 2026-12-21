#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
release=${1:-25}
for probe in JmxMetadataProbe JmxAnnotationScopeProbe; do
    javac --release "$release" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    "${JAVAWC_REFERENCE_JAVA:-java}" -jar "$work/app.jar" >"$work/expected"
    target/debug/javawc-cli compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    target/debug/javawc-cli run "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java $release, $(wc -c < "$work/app.wasm") bytes)"
done
