#!/usr/bin/env bash
# Use the post-11 JRT URI rules for every modular javawc profile.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/JrtResourceProbe.java
jar cfe "$work/app.jar" JrtResourceProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" > "$work/expected"
if (( $# == 0 )); then set -- 11 17 21 25; fi
for version in "$@"; do
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" > "$work/actual" || { cat "$work/actual"; exit 1; }
    diff -u "$work/expected" "$work/actual"
    echo "PASS JrtResourceProbe (Java $version)"
done
