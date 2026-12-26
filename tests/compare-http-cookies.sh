#!/usr/bin/env bash
# Pass --loopback to include real HTTP requests against a local server.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${UNJW_CLI:-target/debug/unjw}
java=${UNJW_REFERENCE_JAVA:-java}
version=${UNJW_JAVA_VERSION:-$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
loopback=()
if [[ ${1:-} == --loopback ]]; then
    loopback=(python3 tests/fixtures/http_cookie_redirect.py "$version")
    shift
fi
if (( $# == 0 )); then
    set -- HttpCookieStoreProbe HttpCookieParseProbe HttpCookieZoneProbe HttpCookieOrderProbe HttpCookieMergeProbe
    if ((version >= 11)); then set -- "$@" HttpCookieManagerProbe; fi
fi
for probe in "$@"; do
    release=8
    server=()
    args=()
    if [[ $probe == HttpCookieManagerProbe ]]; then
        release=11
        server=("${loopback[@]}")
        if (( ${#server[@]} )); then args=(--); fi
    fi
    javac --release "$release" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
    "${server[@]}" "$java" -Dunjw.reference=true -jar "$work/$probe.jar" >"$work/jdk"
    "${server[@]}" "$cli" run --java-version "$version" "$work/$probe.jar" "${args[@]}" >"$work/wc"
    diff -u "$work/jdk" "$work/wc"
    echo "PASS $probe ($version)"
done
