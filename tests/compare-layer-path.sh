#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/LayerPathProbe.java
jar cfe "$work/app.jar" LayerPathProbe -C "$work/classes" .
"$cli" wasm --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
# No external modules were available to the archive compiler.
path="$work/module path"
mkdir -p "$path/plugins" "$path/duplicates"
echo 'module example.plugin { exports example.api; }' >"$work/module-info.java"
echo 'package example.api; public class Plugin { public static int answer() { return 42; } }' >"$work/Plugin.java"
javac --release 11 -d "$path/exploded" "$work/module-info.java" "$work/Plugin.java"
printf X >"$path/exploded/data file.txt"
jar cf "$path/plugins/sample.jar" -C "$path/exploded" .
jar cfe "$path/legacy-1.2.jar" example.api.Plugin -C "$path/exploded" example -C "$path/exploded" 'data file.txt'
cp "$path/plugins/sample.jar" "$path/duplicates/a.jar"
cp "$path/plugins/sample.jar" "$path/duplicates/b.jar"
printf bad >"$path/bad.jar"
"$java" -jar "$work/app.jar" "$path" >"$work/expected"
mv "$work/app.jar" "$work/app.hidden"
"$cli" run --allow-dir "$path" "$work/app.wasm" -- "$path" >"$work/actual" || { cat "$work/actual"; exit 1; }
diff -u "$work/expected" "$work/actual"
"$cli" run --allow-dir "" "$work/app.wasm" -- "$path" denied >"$work/denied"
grep -qx restricted "$work/denied"
echo "PASS LayerPathProbe (Java $release)"
