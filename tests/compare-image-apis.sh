#!/usr/bin/env bash
# Compare Image I/O streams, events, providers, metadata and headless accessibility.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for probe in AccessibilityProbe ImageStreamProbe ImageFileProbe ImageSpiProbe ImageEventProbe ImageStreamCodecProbe ImageCustomStreamProbe ImageMetadataNodeProbe ImageMetadataProbe ImageMetadataFormatProbe; do
    javac --release 25 -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    reference_args=()
    run_args=()
    if [[ $probe == ImageFileProbe ]]; then
        mkdir "$work/files"
        reference_args=("$work/files")
        run_args=(--dir "$work/files::.")
    fi
    "$java" -jar "$work/app.jar" "${reference_args[@]}" >"$work/expected"
    "$cli" compile --java-version 25 "$work/app.jar" -o "$work/$probe.wasm"
    "$cli" run "${run_args[@]}" "$work/$probe.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java 25)"
done
