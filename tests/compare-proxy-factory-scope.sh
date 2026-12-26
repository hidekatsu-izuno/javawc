#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${UNJW_CLI:-target/debug/unjw}
java=${UNJW_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/ProxyFactoryScopeProbe.java
javac --release 8 -Xlint:-options -d "$work/handler" tests/fixtures/ProxyHandlerOriginProbe.java
for probe in ProxyFactoryScopeProbe 'ProxyFactoryScopeProbe$Mixed' ProxyHandlerOriginProbe; do
    classes="$work/classes"
    if [[ $probe == ProxyHandlerOriginProbe ]]; then classes="$work/handler"; fi
    jar cfe "$work/app.jar" "$probe" -C "$classes" .
    "$java" -jar "$work/app.jar" >"$work/expected"
    "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe (Java $version, $(wc -c < "$work/app.wasm") bytes)"
done
