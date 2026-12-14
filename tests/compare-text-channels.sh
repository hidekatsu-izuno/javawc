#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
compare_probe() {
    local probe=$1 release=$2
    javac --release "$release" -encoding UTF-8 -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    "$java" -Dfile.encoding=UTF-8 -jar "$work/app.jar" >"$work/reference"
    "$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $probe (Java $version)"
}
compare_probe TextChannelsProbe 8
if (( version >= 11 )); then
    compare_probe CharsetChannelsProbe 11
fi
