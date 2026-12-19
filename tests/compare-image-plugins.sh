#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/{ImagePluginProbe,ImageCodecOrderProbe}.java
jar cfe "$work/order.jar" ImageCodecOrderProbe -C "$work/classes" .
for mode in manual service; do
    if [[ $mode == service ]]; then
        dir=$work/classes/META-INF/services
        mkdir -p "$dir"
        echo 'ImagePluginProbe$Reader' >"$dir/javax.imageio.spi.ImageReaderSpi"
        echo 'ImagePluginProbe$Writer' >"$dir/javax.imageio.spi.ImageWriterSpi"
    fi
    jar cfe "$work/$mode.jar" ImagePluginProbe -C "$work/classes" .
    for java in "$@"; do
        version=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
        "$java" -Djava.awt.headless=true -jar "$work/$mode.jar" >"$work/expected"
        "$cli" run --java-version "$version" "$work/$mode.jar" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS ImagePluginProbe $mode (Java $version)"
    done
done

for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$java" -Djava.awt.headless=true -cp "$work/manual.jar" ImageCodecOrderProbe >"$work/expected"
    "$cli" run --java-version "$version" "$work/order.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageCodecOrderProbe (Java $version)"
done
