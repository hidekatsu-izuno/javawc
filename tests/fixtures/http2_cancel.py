"""Delay one HTTP/2 response and optionally overlap a second one on the same connection."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ssl
import subprocess
import sys
from threading import Event, Thread


def frame(kind, flags, stream, data=b""):
    return (len(data).to_bytes(3, "big") + bytes((kind, flags))
            + stream.to_bytes(4, "big") + data)


def headers(stream):
    return frame(1, 4, stream, b"\x88")  # HPACK static :status 200


class Transfer:
    def __init__(self, key):
        self.target = 5 if key.startswith("mux-5-") else 3
        if key.startswith("head-initial-"):
            self.target = 1
        self.sibling = 8 - self.target if key.startswith("mux-") else None
        self.first = Event()
        self.started = Event()
        self.reset = Event()
        self.code = None
        self.peer = None


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle(self):
        if (isinstance(self.connection, ssl.SSLSocket)
                and self.connection.selected_alpn_protocol() == "h2"):
            key = self.server.current_key
            self.exchange(key, self.server.transfers[key], tls=True)
        else:
            super().handle()

    def do_GET(self):
        _, key, op = self.path.split("/")
        transfer = self.server.transfers.setdefault(key, Transfer(key))
        if op == "connect":
            self.upgrade(key, transfer)
            return
        if op == "prepare":
            self.server.current_key = key
            result = b"ready"
        elif op == "first-started":
            result = b"ready" if transfer.first.wait(10) else b"timeout"
        elif op == "started":
            result = b"ready" if transfer.started.wait(10) else b"timeout"
        elif op == "check":
            if transfer.reset.wait(0.5):
                result = str(transfer.code).encode()
            else:
                result = b"open"
                head = headers(transfer.target) if key.startswith("head") else b""
                transfer.peer.write(head + frame(0, 1, transfer.target, b"final"))
        else:
            result = b"new connection"
        self.send_response(200)
        self.send_header("Content-Length", str(len(result)))
        self.end_headers()
        self.wfile.write(result)

    def upgrade(self, key, transfer):
        assert self.headers["Upgrade"] == "h2c"
        self.close_connection = True
        self.send_response_only(101)
        self.send_header("Connection", "Upgrade")
        self.send_header("Upgrade", "h2c")
        self.end_headers()
        self.exchange(key, transfer, tls=False)

    def exchange(self, key, transfer, tls):
        self.connection.settimeout(25)
        self.wfile.write(frame(4, 0, 0))
        assert self.rfile.read(24) == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
        while True:
            head = self.rfile.read(9)
            if not head:
                if not transfer.reset.is_set():
                    transfer.code = "closed"
                    transfer.reset.set()
                return
            data = self.rfile.read(int.from_bytes(head[:3], "big"))
            kind = head[3]
            stream = int.from_bytes(head[5:], "big")
            if kind == 4 and not head[4]:
                self.wfile.write(frame(4, 1, 0))
                if not tls:
                    if transfer.target == 1:
                        transfer.peer = self.wfile
                        transfer.started.set()
                    else:
                        self.wfile.write(headers(1) + frame(0, 1, 1, b"first"))
            elif tls and kind == 1 and stream == 1 and transfer.target != 1:
                self.wfile.write(headers(1) + frame(0, 1, 1, b"first"))
            elif kind == 1 and stream in (transfer.target, transfer.sibling):
                if stream == transfer.sibling:
                    self.wfile.write(headers(stream) + frame(0, 0, stream, b"prefix-"))
                elif not key.startswith("head"):
                    self.wfile.write(headers(stream) + frame(0, 0, stream, b"partial"))
                transfer.peer = self.wfile
                if transfer.sibling and stream == 3:
                    transfer.first.set()
                else:
                    transfer.started.set()
            elif kind == 3 and stream == transfer.target:
                transfer.code = int.from_bytes(data, "big")
                transfer.reset.set()
            elif kind == 1 and stream == (7 if transfer.sibling else transfer.target + 2):
                if transfer.sibling:
                    self.wfile.write(frame(0, 0, transfer.sibling, b"x" * 8192))
                self.wfile.write(headers(stream) + frame(0, 1, stream, b"reused"))
                if transfer.sibling:
                    self.wfile.write(frame(0, 1, transfer.sibling, b"-suffix"))
                if key.startswith("stream-"):
                    continue
                return

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.transfers = {}
    command = sys.argv[1:]
    args = [str(server.server_port)]
    if command[0] == "--tls":
        _, cert, key, *command = command
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        context.set_alpn_protocols(["h2", "http/1.1"])
        server.socket = context.wrap_socket(server.socket, server_side=True)
        args.append("https")
    Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
    try:
        subprocess.run([*command, *args], check=True, timeout=90)
    finally:
        server.shutdown()
