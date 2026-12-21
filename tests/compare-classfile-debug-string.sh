#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 25 -d "$work/probe" tests/fixtures/DebugStringProbe.java
for debug in -g -g:none; do
    javac --release 25 "$debug" -d "$work" tests/fixtures/DebugStringInput.java
    mv "$work/DebugStringInput.class" "$work/probe/input.bin"
    jar cfe "$work/app.jar" DebugStringProbe -C "$work/probe" .
    java -jar "$work/app.jar" >"$work/ref"
    "$cli" run --java-version 25 "$work/app.jar" >"$work/out"
    diff -u "$work/ref" "$work/out"
    echo "PASS DebugStringProbe ($debug)"
done
