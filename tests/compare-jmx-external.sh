#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
server=
cleanup() {
    if [[ -n $server ]]; then
        kill "$server" 2>/dev/null || true
        wait "$server" 2>/dev/null || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT
cli=target/debug/unjw
javac --release 8 -Xlint:-options -d "$work/host" tests/fixtures/{RmiListServer,JmxExternalServer}.java
javac --release 8 -Xlint:-options -d "$work/guest" tests/fixtures/JmxExternalProbe.java
jar cfe "$work/app.jar" JmxExternalProbe -C "$work/guest" .
java -Djava.rmi.server.hostname=127.0.0.1 -cp "$work/host" JmxExternalServer >"$work/port" &
server=$!
for ((i=0; i<150; i++)); do
    [[ -s $work/port ]] && break
    kill -0 "$server"
    sleep .1
done
read -r port <"$work/port"
for mode in registry jndi; do
    timeout 45s java -jar "$work/app.jar" "$port" "$mode" >"$work/$mode"
done
if (( $# == 0 )); then set -- 25; fi
for version in "$@"; do
    "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    for mode in registry jndi; do
        timeout 600s "$cli" run --allow-net 127.0.0.1 --allow-dir "" "$work/app.wasm" -- "$port" "$mode" >"$work/actual" || {
            diff -u "$work/$mode" "$work/actual" || true
            exit 1
        }
        diff -u "$work/$mode" "$work/actual"
        echo "PASS external JMX client $mode Java $version"
    done
done
