"""Record every HTTP/1.1 attempt, including requests receiving no response."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import subprocess
import sys
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle_request(self):
        self.close_connection = True
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        attempts = self.server.attempts.setdefault(self.path, [])
        attempts.append((self.command, body))
        if "/partial/" in self.path:
            self.wfile.write(b"HTTP/1.1 200 OK\r\nX-Unfinished: ")
            return
        if len(attempts) == 1 or "/always/" in self.path:
            return
        if "/redirect/" in self.path:
            self.send_response(307)
            self.send_header("Location", self.path.replace("/redirect/", "/target/"))
            self.send_header("Connection", "close")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Connection", "close")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_GET = do_HEAD = do_POST = do_PUT = do_DELETE = do_PATCH = handle_request

    def log_message(self, *args):
        pass


with HTTPServer(("127.0.0.1", 0), Handler) as server:
    server.attempts = {}
    thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
    thread.start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=60)
    finally:
        server.shutdown()
        thread.join()
    for path, attempts in sorted(server.attempts.items()):
        print(path, attempts)
