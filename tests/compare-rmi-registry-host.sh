#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
cleanup() {
    if [[ -n ${server:-} ]]; then
        kill "$server" 2>/dev/null || true
        wait "$server" 2>/dev/null || true
    fi
    rm -rf "$work"
}
trap cleanup EXIT
javac --release 8 -Xlint:-options -d "$work" tests/fixtures/RmiRegistry{Host,Client}.java
jar cfe "$work/app.jar" RmiRegistryHost -C "$work" RmiRegistryHost.class
compare_host() {
    local result=$1 port
    shift
    port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
    "$@" "$port" > "$result.host" &
    server=$!
    for ((i=0;i<1800;i++)); do
        if grep -qFx ready "$result.host"; then break; fi
        kill -0 "$server"
        sleep 0.1
    done
    timeout 9s java -cp "$work" RmiRegistryClient "$port" > "$result"
    wait "$server"
    server=
    grep -Fx closed "$result.host"
    cat "$result.host" >> "$result"
}
compare_host "$work/ref" java -Djava.rmi.server.hostname=127.0.0.1 -jar "$work/app.jar"
if (( $# == 0 )); then set -- 25; fi
for release in "$@"; do
    target/debug/javawc-cli compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    compare_host "$work/out" target/debug/javawc-cli run "$work/app.wasm" --
    diff -u "$work/ref" "$work/out"
    echo "PASS OpenJDK client to JRMP registry (Java $release)"
done
