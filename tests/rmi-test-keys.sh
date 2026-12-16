#!/usr/bin/env bash
# Create short-lived test keys in the caller's temporary class path.
set -euo pipefail
work=$1
for role in server client; do
    opts=(-storetype PKCS12 -storepass javawc-fixture -alias "$role")
    store="$work/classes/$role.p12"
    keytool -genkeypair "${opts[@]}" -keystore "$store" -keyalg RSA -keysize 2048 \
        -validity 2 -dname "CN=$role" -ext SAN=ip:127.0.0.1
    keytool -exportcert "${opts[@]}" -keystore "$store" |
        keytool -importcert "${opts[@]}" -keystore "$work/classes/trust.p12" -noprompt
done
