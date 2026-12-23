"""Check the actual POST bytes on both sides of a 307 and on sendAsync."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
import subprocess
import sys


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_POST(self):
        chunked = self.headers.get("Transfer-Encoding", "").lower() == "chunked"
        if chunked:
            data = bytearray()
            while True:
                length = int(self.rfile.readline().split(b";")[0], 16)
                data.extend(self.rfile.read(length))
                assert self.rfile.read(2) == b"\r\n"
                if not length:
                    break
        else:
            data = self.rfile.read(int(self.headers["Content-Length"]))
        assert data == bytes([17]) + bytes(16383) + bytes([41, 31])
        self.server.requests.append(self.path)
        if self.path == "/replay":
            self.send_response(307)
            self.send_header("Location", "/received")
            reply = b""
        else:
            self.send_response(200)
            reply = b"chunked" if chunked else b"fixed"
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.requests = []
    Thread(target=server.serve_forever, daemon=True).start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=180)
        assert server.requests == ["/replay", "/received", "/echo"], server.requests
    finally:
        server.shutdown()
