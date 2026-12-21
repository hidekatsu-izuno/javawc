#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/LoggingInitialLevelProbe.java
jar cfe "$work/probe.jar" LoggingInitialLevelProbe -C "$work/classes" .
mkdir "$work/config"
cat >"$work/config/logging.properties" <<'CONFIG'
.level=WARNING
global.level=SEVERE
custom.level=FINE
added.level=FINER
invalid.level=bad
CONFIG
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" "-Djava.util.logging.config.file=$work/config/logging.properties" -jar "$work/probe.jar" >"$work/reference"
    target/debug/javawc-cli run --java-version "$version" --allow-dir "$work/config::/config" \
        -Djava.util.logging.config.file=/config/logging.properties "$work/probe.jar" >"$work/guest"
    diff -u "$work/reference" "$work/guest"
    echo "PASS LoggingInitialLevelProbe Java $version"
done
