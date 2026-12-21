#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probe=ImageIoGifProbe
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
palette=ImageGifPaletteProbe
javac --release 8 -Xlint:-options -d "$work/palette" "tests/fixtures/$palette.java"
jar cfe "$work/palette.jar" "$palette" -C "$work/palette" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    ref="$work/ref-$version"
    runtime="$work/wasm-$version"
    mkdir -p "$ref" "$runtime"
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run --allow-dir "$runtime::." "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    files=(mode0.gif mode1.gif mode3.gif clear.gif alpha.gif colors.gif full.gif black.gif)
    (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" "${files[@]}") >"$work/expected"
    "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- "${files[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java $version)"
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/palette.jar") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/palette.jar" -o "$work/palette.wasm"
    "$cli" run --allow-dir "$runtime::." "$work/palette.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/palette.jar" check) >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    "$cli" run --allow-dir "$ref::." "$work/palette.wasm" -- check >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $palette (Java $version)"
done
