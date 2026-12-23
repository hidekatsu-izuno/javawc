#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
release=${1:-25}
for probe in JmxModelOperationProbe JmxModelAttributeProbe JmxModelDispatchProbe; do
    javac --release "$release" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
    "${JAVAWC_REFERENCE_JAVA:-java}" -jar "$work/$probe.jar" >"$work/expected"
    target/debug/javawc-cli wasm --java-version "$release" "$work/$probe.jar" -o "$work/$probe.wasm"
    echo "$probe (Java $release) Wasm $(wc -c <"$work/$probe.wasm") bytes"
    target/debug/javawc-cli run "$work/$probe.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java $release)"
done
