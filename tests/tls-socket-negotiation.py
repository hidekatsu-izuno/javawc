"""Exercise both JSSE socket roles against OpenJDK on loopback."""
import select
import subprocess
import sys

java, cli, work, *options = sys.argv[1:]
jdk = [java, "-jar", work + "/app.jar"]
guest = [cli, "run", work + "/app.wasm", "--"]


def exchange(server, client, version, group, scheme, disabled=None, mode="no-create"):
    peer_args = ["observe-denial"] if mode.startswith("peer-deny") else []
    server_args = [mode] if disabled == "server" else peer_args
    client_args = [mode] if disabled == "client" else peer_args
    if mode.startswith("shares-"):
        selected = {"shares-XDH": "EC", "shares-EC": "XDH", "shares-all": "none"}
        client_args = ["expect-" + selected[mode]]
    return run_pair([*server, "server", version, "x25519", "rsa_pss_rsae_sha256", *server_args],
                    [*client, "client", version, group, scheme], client_args)


def run_pair(server, client, client_args):
    with subprocess.Popen(server,
                          stdout=subprocess.PIPE, text=True) as peer:
        try:
            if not select.select([peer.stdout], [], [], 45)[0]:
                raise TimeoutError("no port from server")
            port = peer.stdout.readline().strip()
            if not port.isdecimal():
                raise RuntimeError(f"invalid port {port!r}")
            output = subprocess.check_output([*client, port, *client_args],
                                             timeout=30, text=True)
            reply, _ = peer.communicate(timeout=20)
            if peer.returncode:
                raise RuntimeError(f"server exited with {peer.returncode}")
            return reply.strip(), output.strip()
        finally:
            if peer.poll() is None:
                peer.kill()


if options == ["--certificate-signatures"]:
    # Check the certificate signature independently of TLS 1.3 key-share selection.
    for scheme in ("rsa_pss_rsae_sha256", "rsa_pss_rsae_sha384", "rsa_pss_rsae_sha256,rsa_pkcs1_sha384"):
        for server, client in ((jdk, jdk), (guest, jdk), (jdk, guest)):
            result = exchange(server, client, "TLSv1.2", "x25519", scheme)
            # See COMPATIBILITY.md for the single-credential server difference.
            common = scheme.startswith("rsa_pss_rsae_sha256")
            cert_allowed = server == jdk or "rsa_pkcs1_sha384" in scheme
            expected = "TLSv1.2" if common and cert_allowed else "rejected"
            if result != (expected, expected):
                raise AssertionError((server, client, scheme, result))
        print("PASS TLSv1.2 SHA384withRSA", scheme, flush=True)
    sys.exit(0)

if options == ["--available"]:
    for version in ("TLSv1.2", "TLSv1.3"):
        cases = ((jdk, jdk, []), (guest, jdk, []), (jdk, guest, []),
                 (jdk, guest, ["host"]), (jdk, guest, ["address"]))
        for server, client, args in cases:
            result = run_pair([*server, "server", version], [*client, "client", version], args)
            if result != (f"0/4/2/0\n{version}",) * 2:
                raise AssertionError((server, client, result))
        print("PASS", version, "available", flush=True)
    sys.exit(0)

# OpenJDK sends both shares in one ClientHello. OpenSSL 3.0 sends only one.
for mode in ("shares-XDH", "shares-EC", "shares-all"):
    expected = "rejected" if mode == "shares-all" else "TLSv1.3"
    for server in (jdk, guest):
        result = exchange(server, jdk, "TLSv1.3", "x25519", "rsa_pss_rsae_sha256", "server", mode)
        if result != (expected, expected):
            raise AssertionError((server, mode, result))
    print("PASS TLSv1.3 server", mode, flush=True)

for version in ("TLSv1.2", "TLSv1.3"):
    for group, scheme, expected in (("x25519", "rsa_pss_rsae_sha256", version),
                                    ("secp256r1", "rsa_pss_rsae_sha256", "rejected"),
                                    ("x25519", "rsa_pss_rsae_sha384", "rejected")):
        for server, client in ((jdk, jdk), (guest, jdk), (jdk, guest)):
            result = exchange(server, client, version, group, scheme)
            if result != (expected, expected):
                raise AssertionError((server, client, version, group, scheme, result))
        print("PASS", version, group, scheme, expected, flush=True)

    for mode in ("peer-allow", "peer-deny", "peer-deny-io", "no-create", "deny-cipher", "deny-io", "deny-group", "deny-scheme"):
        for disabled in ("server", "client"):
            for server, client in ((jdk, jdk), (guest, jdk), (jdk, guest)):
                result = exchange(server, client, version, "x25519", "rsa_pss_rsae_sha256", disabled, mode)
                expected = version if mode == "peer-allow" else "rejected"
                if result != (expected, expected):
                    raise AssertionError((server, client, version, disabled, mode, result))
            print("PASS", version, disabled, mode, flush=True)
