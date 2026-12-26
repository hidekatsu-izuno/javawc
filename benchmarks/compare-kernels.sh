#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for main in ArenaEdgeProbe RegexEdgeProbe SimdP2Bench; do
    javac --release 17 -d "$work/$main" "benchmarks/$main.java"
    jar cfe "$work/$main.jar" "$main" -C "$work/$main" .
    target/debug/unjw wasm --java-version 17 "$work/$main.jar" -o "$work/$main.wasm"
    java -jar "$work/$main.jar" >"$work/reference"
    target/debug/unjw run --allow-dir "" "$work/$main.wasm" >"$work/result"
    if [[ $main == SimdP2Bench ]]; then
        for file in reference result; do
            echo "$file"
            cat "$work/$file"
            cut -f1,2,4 "$work/$file" >"$work/$file.values"
        done
        diff -u "$work/reference.values" "$work/result.values"
    else
        diff -u "$work/reference" "$work/result"
    fi
    echo "PASS $main"
done
