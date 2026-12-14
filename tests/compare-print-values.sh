#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then
    set -- PrintDocProbe PrintAttributeProbe PrintRangesProbe
fi
for probe in "$@"; do
    javac --release 8 -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
    java -Djava.awt.headless=true -jar "$work/$probe.jar" >"$work/expected"
    "$cli" run --java-version "${JAVAWC_JAVA_VERSION:-25}" "$work/$probe.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe"
done
