#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then
    set -- CertificateSelectorNamesProbe AuthPolicyProviderProbe SignedObjectProbe SecureRandomParametersProbe CertificateVerifyProviderProbe DrbgParametersProbe PkixRevocationProbe CertificateSerializationProbe
fi
failed=0
for probe in "$@"; do
    out="$work/$probe"
    mkdir -p "$out"
    if [[ $probe == CertificateSelectorNamesProbe || $probe == CertificateSerializationProbe || $probe == CertificateVerifyProviderProbe ]]; then
        openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
            -addext "subjectAltName=DNS:javawc.test,IP:127.0.0.1" -subj /CN=javawc.test -days 1 -keyout "$work/key.pem" -outform DER -out "$out/actual.cer"
    fi
    if javac --release 17 -sourcepath tests/fixtures -d "$out" "tests/fixtures/$probe.java" &&
       jar cfe "$out.jar" "$probe" -C "$out" . &&
       "${JAVAWC_REFERENCE_JAVA:-java}" -jar "$out.jar" >"$out.expected" &&
       timeout 360s target/debug/javawc-cli run --java-version 25 "$out.jar" >"$out.actual" &&
       diff -u "$out.expected" "$out.actual"; then
        echo "PASS $probe"
    else
        echo "FAIL $probe" >&2
        failed=1
    fi
done
exit "$failed"
