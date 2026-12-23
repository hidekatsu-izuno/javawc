#!/usr/bin/env bash
# javawc deliberately keeps the standard registry private to the Wasm instance.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work" tests/fixtures/RmiRegistryHost.java
jar cfe "$work/app.jar" RmiRegistryHost -C "$work" RmiRegistryHost.class
if (( $# == 0 )); then set -- 25; fi
for release in "$@"; do
    target/debug/javawc-cli wasm --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    python3 - "$work/app.wasm" <<'PY'
import socket, subprocess, sys
with socket.socket() as probe:
    probe.bind(("127.0.0.1", 0))
    address = probe.getsockname()
with subprocess.Popen(["target/debug/javawc-cli", "run", sys.argv[1], "--", str(address[1])],
                      stdin=subprocess.PIPE, stdout=subprocess.PIPE) as guest:
    try:
        assert guest.stdout.readline().strip() == b"ready"
        with socket.socket() as peer:
            peer.settimeout(2)
            try:
                peer.connect(address)
            except ConnectionRefusedError:
                pass
            else:
                raise AssertionError("standard RMI listener exposed")
        with socket.socket() as owner:
            owner.bind(address)
        out, _ = guest.communicate(b"x\n", timeout=30)
        assert guest.returncode == 0 and out.strip() == b"closed", out
    finally:
        if guest.poll() is None:
            guest.kill()
PY
    echo "PASS private RMI registry (Java $release)"
done
