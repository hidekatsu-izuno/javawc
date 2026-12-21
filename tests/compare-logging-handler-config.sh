#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=${PROBE:-LoggingHandlerConfigProbe}
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/probe.jar" "$probe" -C "$work/classes" .
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -jar "$work/probe.jar" >"$work/reference"
    if [[ ${REFERENCE_ONLY:-} == 1 ]]; then
        echo "Java $version"
        cat "$work/reference"
        continue
    fi
    target/debug/javawc-cli run --java-version "$version" "$work/probe.jar" >"$work/guest"
    diff -u "$work/reference" "$work/guest"
    echo "PASS $probe Java $version"
done
