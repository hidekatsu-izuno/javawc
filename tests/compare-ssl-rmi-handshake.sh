#!/usr/bin/env bash
# Exercise both directions with a fresh client and server certificate.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=SslRmiHandshakeProbe
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
for role in server client; do
    opts=(-storetype PKCS12 -storepass javawc-fixture -alias "$role")
    store="$work/classes/$role.p12"
    keytool -genkeypair "${opts[@]}" -keystore "$store" -keyalg RSA -keysize 2048 \
        -validity 2 -dname "CN=$role" -ext SAN=ip:127.0.0.1
    keytool -exportcert "${opts[@]}" -keystore "$store" |
        keytool -importcert "${opts[@]}" -keystore "$work/classes/trust.p12" -noprompt
done
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$cli" compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    python3 tests/ssl-rmi-handshake.py "$java" "$cli" "$work" "$release"
done
