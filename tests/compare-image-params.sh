#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/ImageParamsProbe.java
jar cfe "$work/app.jar" ImageParamsProbe -C "$work/classes" .
"$java" -Djava.awt.headless=true -jar "$work/app.jar" >"$work/ref"
"$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/saved.jar"
"$cli" run "$work/app.wasm" >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS ImageParamsProbe (Java $version)"
javac --release 8 -Xlint:-options -d "$work/writer" tests/fixtures/ImageWriterRegionProbe.java
jar cfe "$work/region.jar" ImageWriterRegionProbe -C "$work/writer" .
formats=(PNG BMP)
if (( version >= 9 )); then formats+=(TIFF); fi
"$java" -Djava.awt.headless=true -jar "$work/region.jar" "${formats[@]}" >"$work/ref"
"$cli" compile --java-version "$version" "$work/region.jar" -o "$work/region.wasm"
mv "$work/region.jar" "$work/writer-saved.jar"
"$cli" run "$work/region.wasm" -- "${formats[@]}" >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS ImageWriterRegionProbe (Java $version)"
