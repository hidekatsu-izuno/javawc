#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=SerializedConcurrentMapProbe
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    for mode in emit compact locks; do
        read_mode=read
        if [[ $mode == compact ]]; then read_mode=read-compact; fi
        if [[ $mode == locks ]]; then read_mode=read-locks; fi
        "$java" -jar "$work/app.jar" "$mode" >"$work/java.ser"
        "$java" -jar "$work/app.jar" "$read_mode" <"$work/java.ser" >"$work/expected"
        "$cli" run --allow-dir "" "$work/app.wasm" -- "$read_mode" <"$work/java.ser" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        if [[ $mode == locks ]]; then
            "$cli" run --allow-dir "" "$work/app.wasm" -- locks >"$work/guest.ser"
            "$java" -jar "$work/app.jar" read-locks <"$work/guest.ser" >"$work/actual"
            diff -u "$work/expected" "$work/actual"
            cmp "$work/java.ser" "$work/guest.ser"
        fi
        echo "PASS $probe $mode Java $version"
    done
done
