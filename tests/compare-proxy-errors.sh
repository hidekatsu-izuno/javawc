#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probes=(ProxyNullArgumentsProbe ProxyResultErrorsProbe ProxyRejectionProbe)
defaults=(ProxyDefaultProbe ProxyDefaultErrorsProbe)
case ${1:-} in
    --arguments) shift ;;
    --defaults) probes=("${defaults[@]}"); shift ;;
    --loaders) probes=(ProxySignatureVisibilityProbe); shift ;;
    *) probes+=("${defaults[@]}" ProxySignatureVisibilityProbe) ;;
esac
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for probe in "${probes[@]}"; do
    minimum=8
    if [[ $probe == ProxyDefault* ]]; then minimum=17; fi
    if [[ $probe == ProxySignatureVisibilityProbe ]]; then
        minimum=11
        javac --release "$minimum" -Xlint:-options -d "$work/$probe" \
            "tests/fixtures/$probe.java" tests/fixtures/ProxySignatureInterface.java
        # Only the test's loader may define these classes.
        for file in "$work/$probe"/{ProxySignatureInterface,ProxySignatureValue,ProxyReturn*}.class; do
            mv "$file" "${file%.class}.bin"
        done
    else
        javac --release "$minimum" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    fi
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    for java in "$@"; do
        version=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
        if (( version < minimum )); then continue; fi
        "$java" -jar "$work/app.jar" >"$work/expected"
        "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run "$work/app.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $version, $(wc -c < "$work/app.wasm") bytes)"
    done
done
