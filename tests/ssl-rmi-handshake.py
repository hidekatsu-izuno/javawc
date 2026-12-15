"""Check client and server interoperation with OpenJDK and with one another."""
import select
import subprocess
import sys

java, cli, work, release = sys.argv[1:]
jvm = [java, "-jar", work + "/app.jar"]
guest = [cli, "run", work + "/app.wasm", "--"]


def exchange(server, client, protocol, anonymous=False):
    mode = ["anonymous"] if anonymous else []
    role = "anonymous" if anonymous else "client"
    with subprocess.Popen([*server, "server", protocol, *mode], stdout=subprocess.PIPE, text=True) as peer:
        try:
            if not select.select([peer.stdout], [], [], 60)[0]:
                raise TimeoutError("server did not report its port")
            port = peer.stdout.readline().strip()
            if not port.isdecimal():
                raise RuntimeError(f"server failed before accepting connections: {port!r}")
            output = subprocess.check_output([*client, role, protocol, port], text=True, timeout=45)
            reply, _ = peer.communicate(timeout=20)
            if peer.returncode:
                raise RuntimeError(f"server exited with status {peer.returncode}")
            return reply.strip(), output.strip()
        finally:
            if peer.poll() is None:
                peer.kill()


for protocol in ["TLSv1.2", "TLSv1.3"]:
    reference = exchange(jvm, jvm, protocol)
    for server, client in [(jvm, guest), (guest, jvm), (guest, guest)]:
        result = exchange(server, client, protocol)
        if result != reference:
            raise AssertionError((reference, result))
        src = "javawc" if client is guest else "OpenJDK"
        dst = "javawc" if server is guest else "OpenJDK"
        print(f"PASS Java {release} {protocol} {src} -> {dst} {result}", flush=True)
    for server in (jvm, guest):
        rejected = exchange(server, jvm, protocol, anonymous=True)
        if rejected != ("rejected", "closed"):
            raise AssertionError(rejected)
    print(f"PASS Java {release} {protocol} missing client certificate", flush=True)
