#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work" tests/fixtures/{RegexRegionPairProbe,ValidationBundleCache,OpenJdkXsltIssues,XmlValidationIdProbe,XmlValidationStaxProbe,XmlTransformStaxProbe,XmlLiteralStylesheetProbe,OpenJdkImageIssues,ImageBmpBandsProbe,ImageBmpDestinationProbe,ImageBmpRasterProbe,ImageJpegBandsProbe}.java
javac --release 11 -d "$work" tests/fixtures/OpenJdkTiffIssues.java
cp tests/fixtures/ValidationScriptProbe/ValidationMessages*.properties "$work/"
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ {sub(/^1\./,"",$3);print $3}')
    "$java" -version
    "$java" -cp "$work" ValidationBundleCache
    "$java" -cp "$work" RegexRegionPairProbe
    "$java" -cp "$work" XmlValidationIdProbe
    "$java" -cp "$work" XmlValidationStaxProbe subtree
    "$java" -cp "$work" OpenJdkXsltIssues
    "$java" -cp "$work" XmlLiteralStylesheetProbe
    "$java" -Djava.awt.headless=true -cp "$work" OpenJdkImageIssues
    "$java" -Djava.awt.headless=true -cp "$work" ImageBmpBandsProbe diagnostic |
        grep -E '^write [145] false \[0, 1, 2\] |^read 2 (\[3\]/\[0\]|\[0\]/\[3\]|\[0\]/null) '
    "$java" -Djava.awt.headless=true -cp "$work" ImageBmpDestinationProbe
    "$java" -Djava.awt.headless=true -cp "$work" ImageBmpRasterProbe rle-diagnostic
    "$java" -Djava.awt.headless=true -cp "$work" ImageJpegBandsProbe two-band-diagnostic
    if (( version >= 11 )); then
        "$java" -Djava.awt.headless=true -cp "$work" OpenJdkTiffIssues
    fi
done
