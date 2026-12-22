"""Hold the final byte until the client has tried to cancel its pending request."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from select import select
import subprocess
import sys
from threading import Event, Thread


class Transfer:
    def __init__(self):
        self.started = Event()
        self.check = Event()
        self.done = Event()
        self.result = b"timeout"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        if self.path == "/early":
            self.send_response(200)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")
            return
        _, key, operation = self.path.split("/")
        transfer = self.server.transfers.setdefault(key, Transfer())
        if operation == "body":
            self.send_response(200)
            chunks = {
                "chunk-data": (b"2\r\na", b"b\r\n0\r\n\r\n"),
                "chunk-cr": (b"1\r\na", b"\r\n1\r\nb\r\n0\r\n\r\n"),
                "chunk-size": (b"1\r\na\r\n", b"1\r\nb\r\n0\r\n\r\n"),
            }
            if key in chunks:
                self.send_header("Transfer-Encoding", "chunked")
            elif key == "until-close":
                self.send_header("Connection", "close")
                self.close_connection = True
            else:
                self.send_header("Content-Length", "2")
            first, last = chunks.get(key, (b"a", b"b"))
            self.end_headers()
            self.wfile.write(first)
            transfer.started.set()
            if not transfer.check.wait(30):
                return
            if select([self.connection], [], [], 0.4)[0]:
                self.close_connection = True
                try:
                    if self.connection.recv(1):
                        raise AssertionError("unexpected pipelined request")
                except ConnectionResetError:
                    pass
                transfer.result = b"closed"
            else:
                transfer.result = b"open"
                self.wfile.write(last)
            transfer.done.set()
            return
        if operation == "started":
            result = b"ready" if transfer.started.wait(15) else b"timeout"
        else:
            transfer.check.set()
            transfer.done.wait(6)
            result = transfer.result
        self.send_response(200)
        self.send_header("Content-Length", str(len(result)))
        self.end_headers()
        self.wfile.write(result)

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.transfers = {}
    Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=90)
    finally:
        server.shutdown()
