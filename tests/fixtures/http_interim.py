"""Serve informational responses, protocol upgrades and bodyless responses."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Thread


def frame(kind, flags, stream, data=b""):
    return len(data).to_bytes(3, "big") + bytes((kind, flags)) + stream.to_bytes(4, "big") + data


class Peer(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def metadata(self, status):
        self.send_response(status)
        self.send_header("X-Method", self.command)
        if self.path.endswith("/length"):
            self.send_header("Content-Length", "17")
        else:
            self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()

    def do_HEAD(self):
        self.metadata(200)

    do_HeAd = do_head = do_HEAD

    def do_GET(self):
        if self.path.startswith("/304/"):
            self.metadata(304)
            return
        if self.path.startswith("/204/"):
            field = {
                "/204/absent": b"",
                "/204/zero": b"Content-Length: 0\r\n",
                "/204/nonzero": b"Content-Length: 3\r\n",
                "/204/chunked": b"Transfer-Encoding: chunked\r\n",
            }[self.path]
            self.wfile.write(b"HTTP/1.1 204 No Content\r\n"
                             + field + b"\r\n")
            return
        assert self.path == "/id"
        body = str(self.client_address[1]).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def switch(self, body=None):
        self.close_connection = True
        if self.path.endswith("-h2"):
            assert self.headers.get("Upgrade") == "h2c"
            self.wfile.write(b"HTTP/1.1 101 Switching Protocols\r\n"
                             b"Connection: Upgrade\r\nUpgrade: h2c\r\n\r\n")
            if body is not None:
                # After Continue the HTTP/1.1 upload becomes HTTP/2 stream 1.
                self.connection.settimeout(5)
                self.wfile.write(frame(4, 0, 0))
                assert self.rfile.read(24) == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
                self.wfile.write(frame(1, 4, 1, b"\x88") + frame(0, 1, 1, body))
                while header := self.rfile.read(9):
                    self.rfile.read(int.from_bytes(header[:3], "big"))
                    if header[3:5] == b"\x04\x00":
                        self.wfile.write(frame(4, 1, 0))
                return
            # An early switch must not elicit an upload or HTTP/2 preface.
            self.connection.settimeout(5)
            try:
                data = self.rfile.read(1)
            except ConnectionResetError:
                data = b""
            except TimeoutError:
                data = b"timeout"
            self.server.upgrade_reads.append(data)
            return
        self.wfile.write(b"HTTP/1.1 101 Switching Protocols\r\n"
                         b"Connection: Upgrade\r\nUpgrade: other\r\n\r\n")

    def handle_expect_100(self):
        if self.path.startswith("/early"):
            self.switch()
            return False
        return super().handle_expect_100()

    def do_POST(self):
        # BaseHTTPRequestHandler sends 100 before invoking this method.
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if self.path == "/continue-h2":
            self.switch(body)
            return
        if self.path.startswith("/switch"):
            self.switch()
            return
        count = int(self.path[1:]) - int("Expect" in self.headers)
        heads = b"HTTP/1.1 103 Early Hints\r\n\r\n" * count
        self.close_connection = True
        self.wfile.write(heads + b"HTTP/1.1 200 OK\r\nConnection: close\r\n"
                         b"Content-Length: 4\r\n\r\n" + body)

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Peer) as server:
    server.daemon_threads = False
    server.upgrade_reads = []
    thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
    thread.start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=75)
    finally:
        server.shutdown()
        thread.join()

if any(server.upgrade_reads):
    raise AssertionError(f"expected EOF after early upgrade, got {server.upgrade_reads}")
