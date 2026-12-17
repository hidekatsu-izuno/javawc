"""Read the live client socket's Linux memory limits using its loopback tuple."""
from contextlib import ExitStack
import http.server
import re
import ssl
import subprocess
import sys
import threading


class Peer(http.server.BaseHTTPRequestHandler):
    def do_CONNECT(self):
        # Terminate the test tunnel locally. No connection to an external
        # destination is needed to inspect the client's proxy socket.
        self.send_response_only(200, "Connection established")
        self.end_headers()
        self.close_connection = True
        with context.wrap_socket(self.connection, server_side=True) as secure:
            Peer(secure, self.client_address, self.server)

    def do_GET(self):
        client = self.client_address[1]
        server = self.server.server_port
        info = subprocess.check_output([
            "ss", "-tnmH", "src", self.client_address[0], "sport", "=", str(client),
            "dst", "127.0.0.1", "dport", "=", str(server)
        ], text=True)
        limits = re.findall(r"rb(\d+),t\d+,tb(\d+)", info)
        assert len(limits) == 1, info
        receive, send = limits[0]
        data = f"{self.path} from={self.client_address[0]} receive={receive} send={send}".encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


with ExitStack() as stack:
    ports = []
    for tls in (False, True):
        peer = stack.enter_context(http.server.ThreadingHTTPServer(("127.0.0.1", 0), Peer))
        if tls:
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(sys.argv[1], sys.argv[2])
            peer.socket = context.wrap_socket(peer.socket, server_side=True)
        threading.Thread(target=peer.serve_forever, daemon=True).start()
        stack.callback(peer.shutdown)
        ports.append(str(peer.server_port))
    sys.exit(subprocess.run(sys.argv[3:] + ports, timeout=60).returncode)
