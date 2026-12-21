#!/usr/bin/env bash
# Verify preferred, named and supplied providers on the same guest registry.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=target/debug/javawc-cli
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/KeyStore{Order,Provider}Probe.java
for probe in KeyStoreOrderProbe KeyStoreProviderProbe; do
    jar cfe "$work/$probe.jar" "$probe" -C "$work/classes" .
done
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    probes=(KeyStoreOrderProbe KeyStoreProviderProbe)
    if ((version >= 21)); then
        javac --release 21 -d "$work/spi" tests/fixtures/KeyStoreSpiProbe.java
        jar cfe "$work/KeyStoreSpiProbe.jar" KeyStoreSpiProbe -C "$work/spi" .
        probes+=(KeyStoreSpiProbe)
    fi
    for probe in "${probes[@]}"; do
        "$java" -jar "$work/$probe.jar" >"$work/reference"
        "$cli" compile --java-version "$version" "$work/$probe.jar" -o "$work/app.wasm"
        "$cli" run --allow-dir "" "$work/app.wasm" >"$work/guest"
        diff -u "$work/reference" "$work/guest"
        echo "PASS $probe Java $version"
    done
done
