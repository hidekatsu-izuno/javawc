#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probe=AwtControlSerialProbe
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/$probe.jar" "$probe" -C "$work/classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    dir="$work/$version"
    mkdir -p "$dir/data"
    "$cli" wasm --java-version "$version" --web "$work/$probe.jar" -o "$dir/controlserial.wasm"
    "$cli" wasm --java-version "$version" "$work/$probe.jar" -o "$dir/headless.wasm"
    "$java" -Djava.awt.headless=false -jar "$work/$probe.jar" write "$dir/data/jdk.bin"
    python3 tests/fixtures/serve_browser.py "$cli" "$dir" controlserial
    cmp "$dir/data/jdk.bin" "$dir/data/guest.bin"
    "$java" -Djava.awt.headless=false -jar "$work/$probe.jar" read "$dir/data/guest.bin" >"$dir/expected"
    grep -v '^Serving HTTP on ' "$dir/controlserial.log" >"$dir/actual"
    diff -u "$dir/expected" "$dir/actual"
    "$java" -Djava.awt.headless=true -jar "$work/$probe.jar" headless "$dir/data/guest.bin" >"$dir/expected"
    "$cli" run --allow-dir "$dir/data::/data" "$dir/headless.wasm" -- headless /data/jdk.bin >"$dir/actual"
    diff -u "$dir/expected" "$dir/actual"
    echo "PASS $probe (Java $version)"
done
