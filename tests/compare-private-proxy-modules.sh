#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src=tests/fixtures/private-proxy-modules
for module in peer unreadable owner; do
    mkdir -p "$work/src/proxy.$module"
    cp "$src/$module/"*.java "$work/src/proxy.$module/"
done
javac --release 11 --module-source-path "$work/src" -d "$work/classes" "$work/src/"*/*.java
mkdir "$work/lib"
for module in peer unreadable; do
    jar cf "$work/lib/$module.jar" -C "$work/classes/proxy.$module" .
done
owner="$work/classes/proxy.owner"
mv "$owner/proxy/owner/LateLocal.class" "$owner/proxy/owner/LateLocal.bin"
mkdir -p "$owner/META-INF/native-image/fixture"
cp "$src/owner/proxy-config.json" "$owner/META-INF/native-image/fixture/"
jar cfe "$work/app.jar" proxy.owner.OwnerProbe -C "$owner" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ {print $3}')
    for mode in default reads; do
        flags=(--add-modules proxy.unreadable)
        if [[ $mode == reads ]]; then flags+=(--add-reads proxy.owner=proxy.unreadable); fi
        "$java" --module-path "$work/lib:$work/app.jar" "${flags[@]}" -m proxy.owner >"$work/expected"
        "$cli" compile --java-version "$version" --module-path "$work/lib" "${flags[@]}" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run "$work/app.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS OwnerProbe (Java $version, $mode)"
    done
done
