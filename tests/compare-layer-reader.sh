#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
echo 'package child.api; public class Member { static { System.out.println("initialized"); } public static int answer() { return 42; } private static int secret() { return 73; } }' >"$work/Member.java"
javac --release 11 -d "$work/classes" "$work/Member.java" tests/fixtures/LayerReaderProbe.java
mv "$work/classes/child/api/Member.class" "$work/classes/member.bin"
jar cfe "$work/app.jar" LayerReaderProbe -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/expected"
"$cli" wasm --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/app.hidden"
"$cli" run "$work/app.wasm" >"$work/actual" || { cat "$work/actual"; exit 1; }
diff -u "$work/expected" "$work/actual"
echo "PASS LayerReaderProbe (Java $release)"
