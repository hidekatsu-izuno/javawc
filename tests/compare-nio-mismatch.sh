#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/ref" "$work/out"

compare_probe() {
    local name=$1 release=$2
    if (( version < release )); then return; fi
    javac --release "$release" -Xlint:-options -d "$work/$name" "tests/fixtures/$name.java"
    jar cfe "$work/app.jar" "$name" -C "$work/$name" .
    (cd "$work/ref" && "$java" -jar ../app.jar) >"$work/reference"
    "$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $name (Java $version)"
}

compare_probe ByteBufferValuesProbe 8
compare_probe ByteBufferMismatchProbe 11
compare_probe FilesMismatchProbe 12
