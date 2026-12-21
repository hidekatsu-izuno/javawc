#!/usr/bin/env bash
# Resolve placeholders against Java properties before checking the guest path.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=target/debug/javawc-cli
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/Security{Properties,IncludeKey}Probe.java tests/fixtures/DomainPropertiesProbe.java
jar cfe "$work/probe.jar" SecurityPropertiesProbe -C "$work/classes" .
jar cfe "$work/key.jar" SecurityIncludeKeyProbe -C "$work/classes" .
jar cfe "$work/domain.jar" DomainPropertiesProbe -C "$work/classes" .
mkdir "$work/input"
printf '%s\n' 'domain demo { keystore test keystoreType="PKCS${store.suffix}"; };' >"$work/input/domain"
printf 'keystore.type=expanded\n' >"$work/input/extra"
printf 'keystore.type=literal\n' >"$work/input/"'${file}'
printf 'keystore.type=escaped\n' >"$work/input/"'${{file}}'
printf 'keystore.type=broken\n' >"$work/input/"'pre${file'
printf 'keystore.type=${file}\n' >"$work/input/value"
printf 'include ${file}\n' >"$work/input/include"
printf 'include ext${missing}ra\n' >"$work/input/include-missing"
printf 'include ${base}${/}${file}\n' >"$work/input/include-absolute"
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    for name in probe key domain; do
        "$cli" compile --java-version "$version" "$work/$name.jar" -o "$work/$name.wasm"
    done
    "$java" -jar "$work/key.jar" >"$work/reference"
    "$cli" run --allow-dir "" "$work/key.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS SecurityIncludeKeyProbe Java $version"
    "$java" -jar "$work/domain.jar" "file:$work/input/domain" >"$work/reference"
    "$cli" run --allow-dir "$work/input::/data" "$work/domain.wasm" -- file:/data/domain >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS DomainPropertiesProbe Java $version"
    for name in '${file}' '${{file}}' 'pre${file' '${nested}' 'ext${missing}ra' '=ext${missing}ra' value include include-missing include-absolute; do
        prefix=
        if [[ $name == =* ]]; then prefix==; fi
        settings=('-Dfile=extra' '-Dnested=${file}' "-Djava.security.properties=$prefix\${base}\${/}${name#=}")
        "$java" "-Dbase=$work/input" "${settings[@]}" -jar "$work/probe.jar" >"$work/reference"
        "$cli" run --allow-dir "$work/input::/data" -Dbase=/data "${settings[@]}" "$work/probe.wasm" >"$work/actual"
        diff -u "$work/reference" "$work/actual"
        echo "PASS SecurityPropertiesProbe Java $version ($name)"
    done
done
