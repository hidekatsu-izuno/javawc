#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/src/lib/concealed" "$work/src/app/probe"
echo 'module lib {}' >"$work/src/lib/module-info.java"
echo 'package concealed; public class Hidden {}' >"$work/src/lib/concealed/Hidden.java"
echo 'module app { requires lib; }' >"$work/src/app/module-info.java"
{ echo 'package probe;'; cat tests/fixtures/ModuleLayerProbe.java; } >"$work/src/app/probe/ModuleLayerProbe.java"
cp tests/fixtures/LayerBootProbe.java "$work/src/app/probe/"
javac --release 11 --module-source-path "$work/src" -d "$work/classes" -m app,lib
jar cf "$work/lib.jar" -C "$work/classes/lib" .
jar cfe "$work/app.jar" probe.LayerBootProbe -C "$work/classes/app" .
"$java" --module-path "$work/lib.jar:$work/app.jar" -m app >"$work/expected"
"$cli" wasm --java-version "$release" --module-path "$work/lib.jar" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/app.hidden"
mv "$work/lib.jar" "$work/lib.hidden"
"$cli" run "$work/app.wasm" >"$work/actual" || { cat "$work/actual"; exit 1; }
diff -u "$work/expected" "$work/actual"
echo "PASS LayerBootProbe (Java $release)"
