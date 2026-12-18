#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 17 -d "$work/classes" tests/fixtures/DynamicSiteProbe.java
jar cfe "$work/app.jar" DynamicSiteProbe -C "$work/classes" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { print $3 }')
    "$java" -jar "$work/app.jar" >"$work/reference"
    "$cli" compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS DynamicSiteProbe (Java $release)"
done
