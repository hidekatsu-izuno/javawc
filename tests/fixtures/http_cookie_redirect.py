"""Check outgoing cookies across a redirect and a subsequent asynchronous request."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        header = "; ".join(self.headers.get_all("Cookie", []))
        body = header.encode("ascii")
        self.server.seen.append((self.path, header))
        if self.path == "/start":
            self.send_response(302)
            self.send_header("Location", "/private/next")
            self.send_header("Set-Cookie", "sid=before; Path=/; HttpOnly")
            self.send_header("Set-Cookie", "path=local; Path=/private")
            self.send_header("Set-Cookie", "secure=hidden; Secure; Path=/")
        elif self.path == "/private/next":
            self.send_response(200)
            self.send_header("Set-Cookie", "sid=after; Path=/; HttpOnly")
        elif self.path == "/async":
            self.send_response(200)
            self.send_header("Set-Cookie", "sid=removed; Path=/; Max-Age=0")
        else:
            self.send_error(404)
            return
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.seen = []
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], timeout=45, check=True)
    finally:
        server.shutdown()
        thread.join()
    expected = [("/start", ""), ("/private/next", "path=local; sid=before"), ("/async", "sid=after")]
    if server.seen != expected:
        raise AssertionError(server.seen)
