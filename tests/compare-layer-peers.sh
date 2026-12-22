#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
echo 'package api; public class Base { public static int number() { return 40; } }' >"$work/Base.java"
echo 'package friends; public class Helper { public static int two() { return 2; } }' >"$work/Helper.java"
echo 'package internal; public class Hidden {}' >"$work/Hidden.java"
echo 'package impl; public class Child extends api.Base { public static int answer() { return api.Base.number() + friends.Helper.two(); } }' >"$work/Child.java"
javac --release 11 -d "$work/classes" tests/fixtures/LayerPeersProbe.java
javac --release 11 -d "$work/classes/bytes" "$work"/*.java
for file in "$work"/classes/bytes/*/*.class; do mv "$file" "$file.bin"; done
jar cfe "$work/app.jar" LayerPeersProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/expected"
"$cli" wasm --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/app.hidden"
"$cli" run "$work/app.wasm" >"$work/actual" || { cat "$work/actual"; exit 1; }
diff -u "$work/expected" "$work/actual"
echo "PASS LayerPeersProbe (Java $release)"
