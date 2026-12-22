#!/usr/bin/env bash
# Exchange real PKCS#12 files in both directions. Salts make binary comparisons invalid.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes" "$work/stores"
javac --release 25 -d "$work/classes" tests/fixtures/Pkcs12StoreProbe.java
keytool -genkeypair -keyalg EC -alias original -dname CN=Test -validity 2 \
    -storetype PKCS12 -keystore "$work/classes/fixture.p12" -storepass fixturepass
jar cfe "$work/probe.jar" Pkcs12StoreProbe -C "$work/classes" .
"$cli" compile --java-version 25 "$work/probe.jar" -o "$work/probe.wasm"
for mode in normal empty; do
    java -jar "$work/probe.jar" write "$work/stores/java.p12" "$mode" >"$work/reference"
    "$cli" run --allow-dir "$work/stores::/stores" "$work/probe.wasm" -- \
        write /stores/guest.p12 "$mode" >"$work/result"
    diff -u "$work/reference" "$work/result"
    java -jar "$work/probe.jar" read "$work/stores/guest.p12" "$mode" >"$work/reference"
    "$cli" run --allow-dir "$work/stores::/stores" "$work/probe.wasm" -- \
        read /stores/java.p12 "$mode" >"$work/result"
    diff -u "$work/reference" "$work/result"
    echo "PASS Pkcs12StoreProbe ($mode password, Java 25)"
done
