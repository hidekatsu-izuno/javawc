"""Report the connection and stream chosen for each request on a local HTTP/2 peer."""
import http.server
import ssl
import subprocess
import sys
import threading
import time


def frame(kind, flags, stream, body=b""):
    return len(body).to_bytes(3, "big") + bytes([kind, flags]) + stream.to_bytes(4, "big") + body


class Peer(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle(self):
        self.connection.settimeout(15)
        if isinstance(self.connection, ssl.SSLSocket):
            assert self.connection.selected_alpn_protocol() == "h2"
            self.exchange(False)
        else:
            super().handle()

    def do_GET(self):
        assert self.headers.get("Upgrade") == "h2c"
        self.close_connection = True
        self.send_response_only(101)
        self.send_header("Connection", "Upgrade")
        self.send_header("Upgrade", "h2c")
        self.end_headers()
        self.exchange(True)

    def exchange(self, upgrade):
        with self.server.lock:
            self.server.connections += 1
            self.number = self.server.connections
        self.wfile.write(frame(4, 0, 0))
        assert self.rfile.read(24) == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
        while True:
            try:
                header = self.rfile.read(9)
                if not header:
                    break
                kind, flags = header[3:5]
                stream = int.from_bytes(header[5:], "big")
                self.rfile.read(int.from_bytes(header[:3], "big"))
            except ConnectionResetError:
                break
            if kind == 7:
                break
            if kind == 4 and not flags:
                self.wfile.write(frame(4, 1, 0))
                if upgrade:
                    self.respond(1)
                    upgrade = False
            if kind == 1:
                self.respond(stream)
        if self.number == 1:
            self.server.closed_first.set()

    def respond(self, stream):
        if self.number == 2 and stream == 1:
            assert self.server.closed_first.wait(0.5), "idle connection is still open"
        self.wfile.write(frame(1, 4, stream, b"\x88"))
        if self.number == 1 and stream == 1:
            # An active response must outlive the one-second idle timeout.
            time.sleep(1.4)
        body = f"{self.number}/{stream}".encode()
        self.wfile.write(frame(0, 1, stream, body))


args = sys.argv[1:]
with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Peer) as server:
    server.connections = 0
    server.lock = threading.Lock()
    server.closed_first = threading.Event()
    scheme = "http"
    if args[0] == "--tls":
        _, cert, key, *args = args
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        context.set_alpn_protocols(["h2"])
        server.socket = context.wrap_socket(server.socket, server_side=True)
        scheme = "https"
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        subprocess.run(args + [f"{scheme}://127.0.0.1:{server.server_port}/"], check=True, timeout=75)
    finally:
        server.shutdown()
