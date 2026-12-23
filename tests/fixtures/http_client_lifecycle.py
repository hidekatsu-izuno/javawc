"""Hold responses until the probe releases them over an independent client."""
import http.server
import subprocess
import sys
import threading

paths = ("/ordered", "/body", "/aborted-now", "/aborted-close")
started = {path: threading.Event() for path in paths}
released = {path: threading.Event() for path in paths}
observed = []


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        path = self.path
        observed.append(path)
        if path.startswith("/wait/"):
            if not started[path[5:]].wait(15):
                self.send_error(504)
                return
        elif path.startswith("/release/"):
            released[path[8:]].set()
        elif path in started:
            started[path].set()
            if path != "/body" and not released[path].wait(15):
                self.send_error(504)
                return
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Length", "2")
        self.send_header("Connection", "close")
        try:
            self.end_headers()
            self.wfile.write(b"O")
            if path == "/body":
                released[path].wait(15)
            self.wfile.write(b"K")
        except (BrokenPipeError, ConnectionResetError):
            if path not in ("/body", "/aborted-now", "/aborted-close"):
                raise


with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=60)
        expected = [*paths, *("/release" + p for p in paths), *("/wait" + p for p in paths if p != "/body")]
        assert sorted(observed) == sorted(expected), observed
    finally:
        for event in released.values():
            event.set()
        server.shutdown()
