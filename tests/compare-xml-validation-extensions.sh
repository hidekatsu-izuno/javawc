#!/usr/bin/env bash
# Intentional differences from the five tested OpenJDK releases.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/{XmlValidationIdProbe,XmlValidationStaxProbe,XmlTransformStaxProbe}.java
if (($# == 0)); then set -- 25; fi
for probe in XmlValidationIdProbe XmlValidationStaxProbe; do
    jar cfe "$work/probe.jar" "$probe" -C "$work/classes" .
    if [[ $probe == XmlValidationIdProbe ]]; then
        args=()
        printf '%s\n' 'check false false' 'new true true' 'target true true' 'same true true' >"$work/expected"
    else
        args=(subtree)
        printf '%s\n' 'subtree valid' 'events 1' >"$work/expected"
    fi
    for release in "$@"; do
        "$cli" wasm --java-version "$release" "$work/probe.jar" -o "$work/probe.wasm"
        "$cli" run --allow-dir "" "$work/probe.wasm" -- "${args[@]}" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $release)"
    done
done
