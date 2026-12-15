#!/usr/bin/env bash
# Keep the hidden class out of the linked hierarchy.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=${JAVAWC_JAVA_VERSION:-25}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
compare() {
    local probe=$1 main=$2 resource=$3
    local classes="$work/$probe"
    javac --release 17 -d "$classes" "tests/fixtures/$probe.java"
    mv "$classes/${main//.//}\$Body.class" "$classes/$resource"
    jar cfe "$work/app.jar" "$main" -C "$classes" .
    "$java" -jar "$work/app.jar" >"$work/ref"
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    echo "$probe (Java $version) $(wc -c <"$work/app.wasm") bytes"
    "$cli" run "$work/app.wasm" >"$work/actual"
    diff -u "$work/ref" "$work/actual"
    echo "PASS $probe"
}
compare DefinedLookupScopeProbe DefinedLookupScopeProbe lookup.bin
compare SharedBuiltinStateProbe imagestate.SharedBuiltinStateProbe state-body.bin
