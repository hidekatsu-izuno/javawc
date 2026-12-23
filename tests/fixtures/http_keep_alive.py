"""Observe connection identity and hold a partial response until a second request."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Event, Thread


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def finish(self):
        try:
            super().finish()
        finally:
            if getattr(self, "path", None) == "/idle":
                self.server.idle_closed.set()

    def do_GET(self):
        content = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        body = self.command.encode() + b"/" + content
        if self.path == "/wait-idle":
            body = b"expired" if self.server.idle_closed.wait(6) else b"open"
        self.send_response(200)
        self.send_header("X-Connection", str(self.client_address[1]))
        self.send_header("X-Upgrade", self.headers.get("Upgrade", "none"))
        if self.path == "/custom-charset":
            self.send_header("Content-Type", 'text/plain; charset="x-pairs"')
            body = b"\x00A\x00\r\x00\n\x00B\x01\x02\x00"
        if self.path == "/close":
            self.send_header("Connection", "close")
        if self.path == "/chunk":
            self.send_header("Transfer-Encoding", "chunked")
            self.end_headers()
            self.wfile.write(b"4\r\nGET/\r\n0\r\n\r\n")
            return
        if self.path == "/empty":
            body = b""
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if self.path == "/hold":
            self.wfile.write(body[:1])
            if not self.server.release.wait(10):
                self.close_connection = True
                return
            body = body[1:]
        elif self.path == "/release":
            self.server.release.set()
        self.wfile.write(body)

    do_POST = do_GET


if __name__ == "__main__":
    with (ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server,
          ThreadingHTTPServer(("127.0.0.1", 0), Handler) as other):
        server.release = Event()
        server.idle_closed = Event()
        for listener in (server, other):
            Thread(target=listener.serve_forever, daemon=True).start()
        try:
            result = subprocess.run([*sys.argv[1:], str(server.server_port), str(other.server_port)], timeout=45)
        finally:
            server.release.set()
            server.shutdown()
            other.shutdown()
    sys.exit(result.returncode)
