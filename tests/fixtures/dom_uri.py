"""Exercise DOM system IDs without an external network dependency."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path != "/data/sample.xml":
            self.send_error(404)
            return
        body = "<root>café</root>".encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/xml")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_PUT(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        self.server.uploads.append((self.path, body))
        self.send_response(204)
        self.end_headers()

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.uploads = []
    thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
    thread.start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=60)
    finally:
        server.shutdown()
        thread.join()
    print(server.uploads)
