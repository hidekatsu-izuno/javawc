#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work" tests/fixtures/RuntimeVersionProbe.java
jar cfe "$work/app.jar" RuntimeVersionProbe -C "$work" RuntimeVersionProbe.class
"${JAVAWC_REFERENCE_JAVA:-java}" -jar "$work/app.jar" > "$work/ref"
if (( $# == 0 )); then set -- 25 11; fi
for release in "$@"; do
    target/debug/javawc-cli compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    target/debug/javawc-cli run "$work/app.wasm" > "$work/out" || { tail -20 "$work/out"; exit 1; }
    diff -u "$work/ref" "$work/out"
    echo "PASS Runtime.Version (Java $release)"
done
