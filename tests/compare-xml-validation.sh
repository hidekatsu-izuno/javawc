#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for probe in XmlValidationProbe XmlValidationDomProbe XmlValidationSaxProbe XmlValidationReaderProbe XmlValidationEntityProbe XmlValidationLocationProbe XmlValidationStaxProbe XmlValidationResolverProbe XmlValidationRedefineProbe XmlValidationHttpResultProbe XmlValidationDynamicProbe XmlValidationChildProbe XmlValidationReuseProbe XmlValidationSettingsProbe XmlValidationHandlerProbe XmlValidationProviderProbe; do
    sources=("tests/fixtures/$probe.java")
    if [[ $probe == XmlValidationStaxProbe ]]; then
        sources+=(tests/fixtures/XmlTransformStaxProbe.java)
    fi
    javac --release 8 -Xlint:-options -d "$work/$probe" "${sources[@]}"
    jar cfe "$work/probe.jar" "$probe" -C "$work/$probe" .
    for java in "$@"; do
        release=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
        "$java" -jar "$work/probe.jar" >"$work/expected"
        "$cli" compile --java-version "$release" "$work/probe.jar" -o "$work/probe.wasm"
        "$cli" run "$work/probe.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $release)"
    done
done
