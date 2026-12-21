#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir "$root/data"
printf 'one 22\nthree' >"$root/data/data"
printf 'x\000 \000y\000' >"$root/data/wide"
printf '\377' >"$root/data/bad"
compare() {
    local probe=$1 version=$2
    javac --release "$version" -Xlint:-options -cp "$root/classes" -d "$root/classes" "tests/fixtures/$probe.java"
    jar cfe "$root/probe.jar" "$probe" -C "$root/classes" .
    (cd "$root/data" && "$java" -jar ../probe.jar) >"$root/expected"
    "$cli" run --java-version "$release" --allow-dir "$root/data::." "$root/probe.jar" >"$root/actual"
    diff -u "$root/expected" "$root/actual"
    echo "PASS $probe (Java $release)"
}
compare ScannerFilesProbe 8
if (( release >= 10 )); then
    compare ScannerFilesCharsetProbe 10
fi
