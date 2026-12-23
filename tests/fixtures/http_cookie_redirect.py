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
            self.send_header("Set-Cookie", "path=local; Path=/private; Expires=Sun Jan 01 2040 12:30:45 GMTNepal Time")
            self.send_header("Set-Cookie", "secure=hidden; Secure; Path=/")
        elif self.path == "/private/next":
            self.send_response(200)
            self.send_header("Set-Cookie", "sid=after; Path=/; HttpOnly; Expires=Sun Jan 01 2040 12:30:45 GMTLord Howe Daylight Time")
        elif self.path == "/async":
            self.send_response(200)
            self.send_header("Set-Cookie", "sid=removed; Path=/; Max-Age=0")
        elif self.path == "/" + "x" * 864:
            self.send_response(200)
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
        subprocess.run([*sys.argv[2:], str(server.server_port)], timeout=45, check=True)
    finally:
        server.shutdown()
        thread.join()
    redirected = "sid=before; path=local" if int(sys.argv[1]) <= 11 else "path=local; sid=before"
    expected = [("/start", ""), ("/private/next", redirected), ("/async", "sid=after")]
    if server.seen[:-1] != expected or server.seen[-1][0] != "/" + "x" * 864:
        raise AssertionError(server.seen)
    cookies = server.seen[-1][1].split("; ")
    if sorted(int(cookie.split("=")[1]) for cookie in cookies) != list(range(32)):
        raise AssertionError(cookies)
