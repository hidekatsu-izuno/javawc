#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=target/debug/javawc-cli
javac --release 8 -Xlint:-options -d "$work/api" tests/fixtures/DesktopApiProbe.java
javac --release 11 -d "$work/stub" tests/fixtures/DesktopUnsupportedProbe.java
jar cfe "$work/api.jar" DesktopApiProbe -C "$work/api" .
jar cfe "$work/stub.jar" DesktopUnsupportedProbe -C "$work/stub" .
jdk=$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")
mapfile -t names < <(jmod list "$jdk/jmods/java.desktop.jmod" | sed -n 's|^classes/java/awt/desktop/\(.*\)\.class$|\1|p' | sort)
test "${#names[@]}" -eq 30
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    if ((version >= 9)) && [[ ${DESKTOP_API_ONLY:-0} != 1 ]]; then
        "$cli" run --java-version "$version" "$work/stub.jar" >"$work/result"
        grep -qx unsupported "$work/result"
        echo "PASS DesktopUnsupportedProbe Java $version"
    fi
    "$java" -jar "$work/api.jar" "${names[@]}" >"$work/expected"
    "$cli" run --java-version "$version" "$work/api.jar" -- "${names[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS DesktopApiProbe Java $version"
done
