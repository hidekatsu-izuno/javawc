#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
classes=$work/classes
mkdir -p "$classes/META-INF/services"
printf '%s\n' 'TextSpiProbe$Numbers' 'TextSpiSelectionProbe$ParentNumbers' > "$classes/META-INF/services/java.text.spi.NumberFormatProvider"
for entry in BreakIterator:Breaks Collator:Order DateFormat:Dates DateFormatSymbols:Months DecimalFormatSymbols:Decimals; do
    echo "TextSpiSelectionProbe\$${entry#*:}" > "$classes/META-INF/services/java.text.spi.${entry%:*}Provider"
done
javac --release 8 -Xlint:-options -d "$classes" tests/fixtures/TextSpi{,Selection}Probe.java
jar cfe "$work/spi.jar" TextSpiSelectionProbe -C "$classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$cli" compile --java-version "$version" "$work/spi.jar" -o "$work/app.wasm"
    for order in SPI,CLDR CLDR,SPI default SPI; do
        "$java" -jar "$work/spi.jar" "$order" >"$work/expected"
        "$cli" run "$work/app.wasm" -- "$order" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS TextSpiSelectionProbe (Java $version, $order)"
    done
done
