#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probe=JmxNotificationWireProbe
javac --release 8 -Xlint:-options -d "$work/ref" tests/fixtures/JmxNotificationStreams.java
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    opens=()
    if ((version >= 9)); then
        opens=(--add-opens java.management/javax.management.monitor=ALL-UNNAMED
               --add-opens java.management/javax.management.remote=ALL-UNNAMED)
    fi
    "$java" "${opens[@]}" -cp "$work/ref" JmxNotificationStreams >"$work/streams"
    mapfile -t streams <"$work/streams"
    [[ ${#streams[@]} == 6 ]]
    "$java" -jar "$work/app.jar" "${streams[@]}" >"$work/reference"
    target/debug/javawc-cli wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    target/debug/javawc-cli run "$work/app.wasm" -- "${streams[@]}" >"$work/guest"
    diff -u <(tail -n +2 "$work/reference") <(tail -n +2 "$work/guest")
    "$java" -jar "$work/app.jar" "$(head -n 1 "$work/guest")" >"$work/roundtrip"
    grep -Fxq PASS "$work/roundtrip"
    echo "PASS $probe (Java $version)"
done
