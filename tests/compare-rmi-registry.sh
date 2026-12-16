#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/RmiRegistryProbe.java
port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
jar cfe "$work/app.jar" RmiRegistryProbe -C "$work/classes" .
timeout 30s java -Djava.rmi.server.hostname=127.0.0.1 -jar "$work/app.jar" "$port" > "$work/ref"
if (( $# == 0 )); then set -- 25; fi
for release in "$@"; do
    target/debug/javawc-cli compile --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    target/debug/javawc-cli run "$work/app.wasm" -- "$port" > "$work/out"
    diff -u "$work/ref" "$work/out"
    echo "PASS RMI registry (Java $release)"
done
