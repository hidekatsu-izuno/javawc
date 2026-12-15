#!/usr/bin/env bash
# Linux, GNU binutils and JDK 25. Run with tools/low-load after building the CLI.
cd "$(dirname "$0")/.." || exit 1
work=$(mktemp -d) || exit 1
trap 'rm -rf "$work"' EXIT
set -euo pipefail
export JAVAWC_MEASURE_DIR="$work"
awk '/GENERATED_SPARSE_CASES/ {
    for (i=1;i<=512;i++) printf "case %d: return %d;\n", i * 10007, i
    next
} {print}' tests/fixtures/SparseSwitchProbe.java > "$work/SparseSwitchProbe.java"
javac --release 17 -d "$work/classes" tests/fixtures/{SharedBuiltinStateProbe,SharedRuntimeSizeProbe}.java "$work/SparseSwitchProbe.java"
mv "$work/classes/imagestate/SharedBuiltinStateProbe\$Body.class" "$work/classes/state-body.bin"
jar cfe "$work/app.jar" SharedRuntimeSizeProbe -C "$work/classes" .
java -jar "$work/app.jar" > "$work/reference"
cargo test --offline --locked --lib measure_aot::emit_variants -- --ignored --nocapture
cli=target/debug/javawc-cli
"$cli" compile --java-version 25 "$work/app.jar" -o "$work/normal.wasm"
cmp "$work/normal.wasm" "$work/all.wasm"
caches=()
for variant in base join step switch all; do
    cache="$work/$variant"
    mkdir -m 700 "$cache"
    caches+=("$cache")
    JAVAWC_AOT_CACHE_DIR="$cache" "$cli" run "$work/$variant.wasm" > "$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $variant"
done
python3 tests/measure-shared-aot.py "${caches[@]}"
JAVAWC_AOT_CACHE_DIR="$work/all" cargo test --offline --locked --bin javawc-cli measure_aot::compare_dynamic_bodies -- --ignored --nocapture
