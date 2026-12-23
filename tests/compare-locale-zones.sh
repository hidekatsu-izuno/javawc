#!/usr/bin/env bash
# Compare every CLDR short time-zone key against the selected JDKs.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 11 -d "$work/classes" tests/fixtures/LocalizedZoneProbe.java
jar cfe "$work/test.jar" LocalizedZoneProbe -C "$work/classes" .
mapfile -t keys < <(cut -d' ' -f1 src/runtime_data/locale-zones.txt)
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ {print $3}')
    "$java" -jar "$work/test.jar" "${keys[@]}" >"$work/expected"
    target/debug/javawc-cli run --java-version "$release" "$work/test.jar" -- "${keys[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS LocalizedZoneProbe (Java $release, ${#keys[@]} keys)"
done
