#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=ImageReaderRegionProbe
if [[ ${1:-} == --bmp-bands ]]; then
    shift
    probe=ImageBmpBandsProbe
elif [[ ${1:-} == --codec-bands ]]; then
    shift
    probe=ImageCodecBandsProbe
elif [[ ${1:-} == --bands ]]; then
    shift
    probe=ImagePngReadBandsProbe
elif [[ ${1:-} == --gray-key ]]; then
    shift
    probe=ImageGrayKeyProbe
fi
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    formats=(PNG BMP GIF)
    if (( version >= 9 )); then formats+=(TIFF); fi
    if [[ $probe == ImageCodecBandsProbe ]]; then
        formats=(gif wbmp)
        if (( version >= 9 )); then formats+=(tiff); fi
    fi
    "$java" -Djava.awt.headless=true -jar "$work/app.jar" "${formats[@]}" >"$work/expected"
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" -- "${formats[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java $version)"
done
