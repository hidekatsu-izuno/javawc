#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/PrintWriterDispatchProbe.java
jar cfe "$work/app.jar" PrintWriterDispatchProbe -C "$work/classes" .
for separator in default custom; do
    opts=()
    if [[ $separator == custom ]]; then opts=(-Dline.separator='|'); fi
    "$java" "${opts[@]}" -jar "$work/app.jar" >"$work/expected"
    "$cli" run --java-version "$version" "${opts[@]}" "$work/app.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
done
echo "PASS PrintWriterDispatchProbe (Java $version)"
