#!/usr/bin/env bash
# Requires WABT's wat2wasm. Compile the runtime and application independently.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for module in runtime workload; do
    wat2wasm "tests/fixtures/regions/$module.wat" -o "$work/$module.wasm"
done
cargo run --locked --example measure_regions -- "$work/runtime.wasm" "$work/workload.wasm"
