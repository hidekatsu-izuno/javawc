#!/usr/bin/env bash
# Negotiate in memory, then compare the application record size bound.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=SslCipherOrderProbe
javac --release 11 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
keytool -genkeypair -alias server -keyalg RSA -keysize 2048 -dname CN=localhost \
    -storetype PKCS12 -storepass javawc-fixture -keystore "$work/classes/cipher-order.p12" \
    -validity 3 -noprompt
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { print $3 }')
    "$java" -jar "$work/app.jar" >"$work/expected"
    "$cli" compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java $release)"
done
