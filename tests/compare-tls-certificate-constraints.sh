#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/{SslEnginePair,SslCertificateConstraintsProbe}.java
openssl req -new -x509 -newkey rsa:2048 -nodes -days 3 -subj /CN=Root \
    -addext basicConstraints=critical,CA:TRUE -out "$work/classes/ca.pem" -keyout "$work/root.key" 2>"$work/keygen.log"
openssl req -new -newkey rsa:2048 -nodes -subj /CN=Intermediate -out "$work/ca.csr" -keyout "$work/ca.key" 2>>"$work/keygen.log"
printf '%s\n' 'basicConstraints=critical,CA:TRUE' 'keyUsage=critical,keyCertSign,cRLSign' >"$work/ca-ext"
openssl x509 -req -in "$work/ca.csr" -CA "$work/classes/ca.pem" -CAkey "$work/root.key" \
    -set_serial 3 -days 2 -sha256 -extfile "$work/ca-ext" -out "$work/intermediate.pem"
# Two valid intermediate certificates for the same issuer key.
for bits in 384 512; do
    openssl x509 -req -in "$work/ca.csr" -CA "$work/classes/ca.pem" -CAkey "$work/root.key" \
        -set_serial "$bits" -days 2 "-sha$bits" -extfile "$work/ca-ext" -out "$work/classes/ca$bits.pem"
done
openssl req -new -newkey rsa:2048 -nodes -subj /CN=localhost -out "$work/leaf.csr" -keyout "$work/leaf.key" 2>>"$work/keygen.log"
echo 'keyUsage=critical,digitalSignature,keyEncipherment' >"$work/extensions"
openssl x509 -req -in "$work/leaf.csr" -CA "$work/intermediate.pem" -CAkey "$work/ca.key" \
    -set_serial 2 -days 1 -sha256 -extfile "$work/extensions" -out "$work/leaf.pem"
openssl pkcs12 -export -name server -inkey "$work/leaf.key" -in "$work/leaf.pem" -certfile "$work/intermediate.pem" \
    -passout pass:unjw-fixture -out "$work/classes/cipher-order.p12"
openssl pkcs12 -export -name server -inkey "$work/leaf.key" -in "$work/leaf.pem" \
    -passout pass:unjw-fixture -out "$work/classes/leaf.p12"
openssl x509 -req -in "$work/leaf.csr" -CA "$work/intermediate.pem" -CAkey "$work/ca.key" \
    -set_serial 4 -days 1 -sha256 -extfile "$work/extensions" -out "$work/pss.pem" \
    -sigopt rsa_padding_mode:pss -sigopt rsa_pss_saltlen:24 -sigopt rsa_mgf1_md:sha384
openssl pkcs12 -export -name server -inkey "$work/leaf.key" -in "$work/pss.pem" -certfile "$work/intermediate.pem" \
    -passout pass:unjw-fixture -out "$work/classes/pss.p12"
# Keep the same RSA leaf key and cipher suite. Only the issuer signs with ECDSA.
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj /CN=EcIssuer \
    -out "$work/ec.csr" -keyout "$work/ec.key" 2>>"$work/keygen.log"
openssl x509 -req -in "$work/ec.csr" -CA "$work/classes/ca.pem" -CAkey "$work/root.key" \
    -set_serial 6 -days 2 -sha256 -extfile "$work/ca-ext" -out "$work/ec.pem"
openssl x509 -req -in "$work/leaf.csr" -CA "$work/ec.pem" -CAkey "$work/ec.key" \
    -set_serial 7 -days 1 -sha256 -extfile "$work/extensions" -out "$work/classes/ecdsa.pem"
openssl pkcs12 -export -name server -inkey "$work/leaf.key" -in "$work/classes/ecdsa.pem" \
    -certfile "$work/ec.pem" -passout pass:unjw-fixture -out "$work/classes/ecdsa.p12"
cp "$work/intermediate.pem" "$work/classes/"
keytool -importcert -noprompt -alias root -file "$work/classes/ca.pem" \
    -keystore "$work/trust.p12" -storetype PKCS12 -storepass changeit
probes=(SslCertificateConstraintsProbe)
if [[ ${1:-} == --pkix || ${1:-} == --checker ]]; then
    if [[ $1 == --checker ]]; then
        probes=(PkixCheckerProbe)
    else
        probes+=(PkixBuilderProbe PkixTrustManagerProbe PkixCheckerProbe)
    fi
    shift
    mkdir -p "$work/classes/certs"
    openssl x509 -req -in "$work/leaf.csr" -CA "$work/classes/ca.pem" -CAkey "$work/root.key" \
        -set_serial 5 -days 1 -sha256 -extfile "$work/extensions" -outform DER -out "$work/classes/certs/Direct.der"
    openssl x509 -in "$work/classes/ca.pem" -outform DER -out "$work/classes/certs/Root.der"
    openssl x509 -in "$work/intermediate.pem" -outform DER -out "$work/classes/certs/Inter.der"
    openssl x509 -in "$work/leaf.pem" -outform DER -out "$work/classes/certs/Leaf.der"
    javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/{PkixBuilderProbe,PkixTrustManagerProbe,PkixCheckerProbe}.java
fi
for probe in "${probes[@]}"; do
    jar cfe "$work/$probe.jar" "$probe" -C "$work/classes" .
done
if (( $# == 0 )); then set -- java; fi
for java in "$@"; do
    release=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ { print $3 }')
    release=${release#1.}
    for probe in "${probes[@]}"; do
        "$java" "-Djavax.net.ssl.trustStore=$work/trust.p12" -Djavax.net.ssl.trustStorePassword=changeit -jar "$work/$probe.jar" >"$work/expected"
        SSL_CERT_FILE="$work/classes/ca.pem" target/debug/unjw run --java-version "$release" "$work/$probe.jar" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $release)"
    done
done
