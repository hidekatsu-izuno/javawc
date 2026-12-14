#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/ByteOutputStorageProbe.java
jar cfe "$work/app.jar" ByteOutputStorageProbe -C "$work/classes" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -jar "$work/app.jar" >"$work/expected"
    "$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ByteOutputStorageProbe (Java $version)"
done
