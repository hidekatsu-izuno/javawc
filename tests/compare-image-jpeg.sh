#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for probe in ImageJpegModeProbe JpegExternalTablesProbe ImageJpegBandsProbe ImageJpegCmykProbe; do
    javac --release 8 -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    for java in "$@"; do
        version=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
        ref="$work/$probe-ref-$version"
        runtime="$work/$probe-wasm-$version"
        mkdir -p "$ref" "$runtime"
        reference=$java
        # Java 8 rejected four-component input. Use the build JDK's
        # decoder as the reference for the backported reader.
        if [[ $probe == ImageJpegCmykProbe && $version == 8 ]]; then
            reference=$(dirname "$(command -v javac)")/java
        fi
        (cd "$ref"; "$reference" -Djava.awt.headless=true -jar "$work/app.jar") >"$work/expected"
        "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run --dir "$runtime::." "$work/app.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        if [[ $probe == ImageJpegCmykProbe ]]; then
            echo "PASS $probe (Java $version)"
            continue
        fi
        (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" check) >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        "$cli" run --dir "$ref::." "$work/app.wasm" -- check >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $version)"
    done
done
