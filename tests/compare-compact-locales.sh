#!/usr/bin/env bash
# Run through tools/low-load with a Java 17, 21 or 25 reference VM.
set -euo pipefail
cd "$(dirname "$0")/.."
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mapfile -t tags < <(awk -F '\t' -v v="$version" '$1==v {print $3}' src/runtime_data/compact-formats.tsv | tr ',' '\n' | LC_ALL=C sort -u)
(( ${#tags[@]} > 0 ))
javac --release 17 -d "$work/classes" tests/fixtures/CompactLocaleProbe.java
jar cfe "$work/app.jar" CompactLocaleProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" "${tags[@]}" >"$work/expected"
cli=target/debug/javawc-cli
"$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
"$cli" run "$work/app.wasm" -- "${tags[@]}" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS CompactLocaleProbe (${#tags[@]} locale tags, Java $version)"
