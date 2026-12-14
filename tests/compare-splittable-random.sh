#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
compare_probe() {
    local level=$1 probe=$2 dir="$work/$2"
    mkdir -p "$dir/classes"
    javac --release "$level" -Xlint:-options -d "$dir/classes" "tests/fixtures/$probe.java"
    jar cfe "$dir/probe.jar" "$probe" -C "$dir/classes" .
    "$java" -jar "$dir/probe.jar" >"$dir/expected"
    "$cli" compile --java-version "$release" "$dir/probe.jar" -o "$dir/probe.wasm"
    mv "$dir/probe.jar" "$dir/original.jar"
    "$cli" run "$dir/probe.wasm" >"$dir/actual"
    diff -u "$dir/expected" "$dir/actual"
    echo "PASS $probe (Java $release)"
}
compare_probe 8 SplittableRandomProbe
if ((release >= 11)); then compare_probe 11 SplittableBytesProbe; fi
if ((release >= 17)); then compare_probe 17 SplittableGeneratorProbe; fi
