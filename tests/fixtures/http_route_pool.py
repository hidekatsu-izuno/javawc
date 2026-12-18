"""Loopback TLS origins and two HTTP proxies restricted to those origins."""
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import itertools
import select
import socket
import ssl
import subprocess
import sys
from threading import Thread
from urllib.parse import urlsplit


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    ids = itertools.count()

    def setup(self):
        super().setup()
        self.identity = str(next(self.ids))

    def log_message(self, *args):
        pass

    def do_CONNECT(self):
        if self.path not in self.server.targets:
            self.send_error(403)
            return
        self.close_connection = True
        with socket.create_connection(("127.0.0.1", self.server.targets[self.path])) as target:
            self.send_response_only(200)
            self.end_headers()
            peers = {target: self.connection, self.connection: target}
            while True:
                ready, _, _ = select.select(list(peers), [], [], 12)
                if not ready:
                    return
                for source in ready:
                    data = source.recv(65536)
                    if not data:
                        return
                    peers[source].sendall(data)

    def do_GET(self):
        target = urlsplit(self.path)
        if target.path == "/forbidden-peer-key":
            self.server.forbidden_request = True
        if bool(target.netloc) != bool(self.server.targets):
            self.send_error(400)
            return
        data = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        body = self.command.encode() + b"/" + data
        self.send_response(200)
        self.send_header("X-Connection", self.identity)
        self.send_header("Content-Length", str(len(body)))
        if target.path == "/close":
            self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    do_POST = do_GET


def main(cert, key, command, dh=None):
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    if dh:
        context.load_dh_params(dh)
        context.set_ciphers("ECDHE-RSA-AES128-GCM-SHA256:DHE-RSA-AES128-GCM-SHA256")
    context.set_alpn_protocols(["http/1.1"])
    with ExitStack() as stack:
        servers = []
        origins = {}
        ports = []
        for secure in [True, True, False, False]:
            server = stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), Handler))
            if secure:
                server.socket = context.wrap_socket(server.socket, server_side=True)
                origins[f"127.0.0.1:{server.server_port}"] = server.server_port
            server.forbidden_request = False
            servers.append(server)
            server.targets = {} if secure else origins
            ports.append(str(server.server_port))
            Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
            stack.callback(server.shutdown)
        result = subprocess.run([*command, *ports], timeout=50)
    if any(server.forbidden_request for server in servers):
        raise AssertionError("HTTP request delivered despite a rejected peer key")
    return result.returncode


if __name__ == "__main__":
    assert sys.argv[1] == "--tls"
    dh = sys.argv[5] if sys.argv[4] == "--dh" else None
    sys.exit(main(sys.argv[2], sys.argv[3], sys.argv[7 if dh else 5:], dh))
