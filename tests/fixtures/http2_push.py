"""Loopback HTTP/2 peer using h2c or TLS. Uses the HPACK static table and uncompressed literals."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ssl
import subprocess
import sys
from threading import Event, Thread


release = Event()


def frame(kind, flags, stream, data=b""):
    return (len(data).to_bytes(3, 'big') + bytes((kind, flags))
            + stream.to_bytes(4, 'big') + data)


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle(self):
        if not isinstance(self.connection, ssl.SSLSocket):
            return super().handle()
        if self.connection.selected_alpn_protocol() != "h2":
            # The independent release request explicitly selects HTTP/1.1.
            return super().handle()
        self.connection.settimeout(15)
        self.path = self.server.initial_path
        self.exchange(f"127.0.0.1:{self.server.server_port}".encode(), tls=True)

    def do_GET(self):
        if self.path == "/release":
            self.send_response_only(204)
            self.end_headers()
            release.set()
            return
        if self.path in ("/again", "/size/over"):
            # The second request must reuse the upgraded connection.
            self.send_error(409, "expected stream 3")
            return
        assert self.headers.get("Upgrade") == "h2c"
        self.close_connection = True
        self.connection.settimeout(8)
        self.send_response_only(101)
        self.send_header("Connection", "Upgrade")
        self.send_header("Upgrade", "h2c")
        self.end_headers()
        self.exchange(self.headers["Host"].encode(), tls=False)

    def exchange(self, authority, tls):
        self.wfile.write(frame(4, 0, 0))
        assert self.rfile.read(24) == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
        head = self.rfile.read(9)
        assert head[3] == 4
        settings = self.rfile.read(int.from_bytes(head[:3], "big"))
        self.wfile.write(frame(4, 1, 0))
        if tls:
            # The TLS preface has no HTTP/1.1 request to adopt as stream 1.
            while True:
                head = self.rfile.read(9)
                assert len(head) == 9
                self.rfile.read(int.from_bytes(head[:3], "big"))
                if head[3] == 1:
                    assert int.from_bytes(head[5:], "big") == 1
                    break
        scheme = b"\x87" if tls else b"\x86"

        # :method GET, :scheme, :authority, :path
        def promise(stream_id, path, parent=1):
            headers = (b"\x82" + scheme + b"\x01" + bytes([len(authority)]) + authority
                       + b"\x04" + bytes([len(path)]) + path)
            return frame(5, 4, parent, stream_id.to_bytes(4, "big") + headers)

        if self.path.startswith("/size/"):
            advertised = {int.from_bytes(settings[i:i+2], "big"):
                          int.from_bytes(settings[i+2:i+6], "big")
                          for i in range(0, len(settings), 6)}
            def field(length):
                return b"\x00\x01x" + bytes([length]) + b"a" * length
            # :status 200 costs 42, each x field costs 33 + its value length.
            def size_headers(stream, flags, last_length):
                first = b"\x88" + field(74)
                last = field(last_length)
                if tls:
                    # Keep the same limits across HEADERS and CONTINUATION.
                    return frame(1, flags, stream, first) + frame(9, 4, stream, last)
                return frame(1, flags | 4, stream, first + last)
            data = str(advertised.get(6)).encode()
            self.wfile.write(size_headers(1, 0, 74) + frame(0, 1, 1, data))
        elif self.path in ("/late", "/late-publisher"):
            self.wfile.write(frame(1, 4, 1, b"\x88"))
            if self.path == "/late-publisher":
                self.wfile.write(frame(0, 0, 1, b"first "))
            assert release.wait(60), "Java did not receive the parent headers"
            self.wfile.write(promise(2, b"/late-child")
                             + frame(1, 4, 2, b"\x88")
                             + frame(0, 1, 2, b"late push")
                             + frame(0, 1, 1, b"parent"))
        else:
            self.wfile.write(promise(2, b"/ignored")
                             + promise(4, b"/style")
                             + frame(1, 4, 1, b"\x88")
                             + frame(0, 1, 1, b"main")
                             + frame(1, 4, 4, b"\x88")
                             + frame(0, 1, 4, b"pushed"))
        try:
            while head := self.rfile.read(9):
                self.rfile.read(int.from_bytes(head[:3], "big"))
                if head[3] == 1 and int.from_bytes(head[5:], "big") == 3:
                    if self.path.startswith("/size/"):
                        self.wfile.write(size_headers(3, 1, 75))
                        continue
                    self.wfile.write(promise(6, b"/second", parent=3)
                                     + frame(1, 4, 6, b"\x88")
                                     + frame(0, 1, 6, b"second push")
                                     + frame(1, 4, 3, b"\x88")
                                     + frame(0, 1, 3, b"reused"))
        except (ConnectionResetError, TimeoutError):
            pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    command = sys.argv[1:]
    args = [str(server.server_port)]
    if command[0] in ("--tls", "--untrusted"):
        mode, cert, key, probe, *command = command
        server.initial_path = {
            "Http2PushProbe": "/push",
            "Http2HeaderSizeProbe": "/size/exact",
            "Http2LatePushProbe": "/late",
            "Http2PublisherPushProbe": "/late-publisher",
        }[probe]
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        context.set_alpn_protocols(["h2", "http/1.1"])
        server.socket = context.wrap_socket(server.socket, server_side=True)
        args.append("untrusted" if mode == "--untrusted" else "https")
    Thread(target=server.serve_forever, daemon=True).start()
    try:
        result = subprocess.run([*command, *args], timeout=120)
    finally:
        server.shutdown()
sys.exit(result.returncode)
