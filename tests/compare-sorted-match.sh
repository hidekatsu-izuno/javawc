#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=target/debug/unjw
javac --release 17 -d "$work/classes" tests/fixtures/SortedMatchProbe.java
jar cfe "$work/app.jar" SortedMatchProbe -C "$work/classes" .
"${UNJW_REFERENCE_JAVA:-java}" -jar "$work/app.jar" >"$work/reference"
UNJW_TRACE_OPTIMIZATIONS=1 "$cli" compile --java-version 25 "$work/app.jar" -o "$work/app.wasm" 2> "$work/trace" || {
    cat "$work/trace" >&2
    exit 1
}
cat "$work/trace"
"$cli" run "$work/app.wasm" >"$work/result"
diff -u "$work/reference" "$work/result"
for name in local-collections regex-anchored; do
    grep -qx "unjw optimize $name" "$work/trace" || { echo "Missing optimization $name" >&2; exit 1; }
done
[[ $(grep -cx 'unjw optimize local-collections' "$work/trace") == 6 ]]
echo "PASS sorted lookup, integer interpolation and anchored captures"
