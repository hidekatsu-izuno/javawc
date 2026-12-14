"""Record requests that survived cancellation before executor admission."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        self.server.paths.append(self.path)
        self.send_response(200)
        self.send_header("Content-Length", "2")
        self.end_headers()
        self.wfile.write(b"ok")

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.paths = []
    Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=90)
    finally:
        server.shutdown()
    print("sent", sorted(server.paths))
