#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${UNJW_CLI:-target/debug/unjw}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probes=(ImageJpegModeProbe JpegExternalTablesProbe ImageJpegBandsProbe ImageJpegCmykProbe)
if [[ ${1:-} == --icc ]]; then
    shift
    probes=(ImageJpegIccProbe)
    javac --release 8 -Xlint:-options -d "$work/generator" tests/fixtures/ImageJpegIccWriter.java
fi
if (( $# == 0 )); then set -- "${UNJW_REFERENCE_JAVA:-java}"; fi
for probe in "${probes[@]}"; do
    javac --release 8 -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    for java in "$@"; do
        version=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
        ref="$work/$probe-ref-$version"
        runtime="$work/$probe-wasm-$version"
        mkdir -p "$ref" "$runtime"
        if [[ $probe == ImageJpegIccProbe ]]; then
            files=(1000.jpg 1003.jpg 1004.jpg split.jpg curves.jpg matrix.jpg lut8.jpg lut16.jpg forward.jpg mab.jpg float-xyz.jpg float-lab.jpg float-curves.jpg long-float.jpg)
            if (( version >= 17 )); then files+=(bad-grid.jpg bad-float.jpg); fi
            (cd "$ref"; "$java" -Djava.awt.headless=true -cp "$work/generator" ImageJpegIccWriter)
            (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" "${files[@]}") >"$work/expected"
            "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
            "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- "${files[@]}" >"$work/actual"
            diff -u "$work/expected" "$work/actual"
            echo "PASS $probe (Java $version)"
            continue
        fi
        reference=$java
        # Java 8 rejected four-component input. Use the build JDK's
        # decoder as the reference for the backported reader.
        if [[ $probe == ImageJpegCmykProbe && $version == 8 ]]; then
            reference=$(dirname "$(command -v javac)")/java
        fi
        (cd "$ref"; "$reference" -Djava.awt.headless=true -jar "$work/app.jar") >"$work/expected"
        "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run --allow-dir "$runtime::." "$work/app.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        if [[ $probe == ImageJpegCmykProbe ]]; then
            echo "PASS $probe (Java $version)"
            continue
        fi
        (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" check) >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- check >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $version)"
    done
done
