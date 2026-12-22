#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/data"
echo '<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="n" type="xs:integer"/></xs:schema>' >"$work/data/child.xsd"
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/XmlValidatorResetProbe.java
jar cfe "$work/app.jar" XmlValidatorResetProbe -C "$work/classes" .
if (($# == 0)); then set -- java; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -jar "$work/app.jar" "file:$work/data/" >"$work/ref"
    "$cli" wasm --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run --allow-dir "$work/data::/data" --allow-net "" "$work/app.wasm" -- file:/data/ >"$work/actual"
    sed '/^reset-/d' "$work/ref" >"$work/expected"
    sed '/^reset-/d' "$work/actual" >"$work/normal"
    diff -u "$work/expected" "$work/normal"
    grep '^reset-' "$work/ref"
    grep '^reset-' "$work/actual"
    echo "PASS XmlValidatorResetProbe access settings (Java $release)"
done
