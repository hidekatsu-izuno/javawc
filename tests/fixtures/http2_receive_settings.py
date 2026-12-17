"""Confirm configured HTTP/2 receive SETTINGS and connection credit on loopback."""
import base64
import http.server
import ssl
import subprocess
import sys
import threading

from struct import iter_unpack


def frame(kind, flags, stream, payload=b""):
    return len(payload).to_bytes(3, "big") + bytes((kind, flags)) + stream.to_bytes(4, "big") + payload


def selected(payload):
    return {kind: value for kind, value in sorted(iter_unpack("!HI", payload)) if kind in (1, 2, 3, 4, 5)}


def table_update(size):
    # HPACK dynamic table size update with a five-bit integer prefix.
    if size < 31:
        return bytes([0x20 | size])
    encoded = bytearray([0x3f])
    size -= 31
    while size >= 128:
        encoded.append(0x80 | (size & 127))
        size >>= 7
    encoded.append(size)
    return bytes(encoded)


class Peer(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle(self):
        self.connection.settimeout(10)
        if isinstance(self.connection, ssl.SSLSocket):
            assert self.connection.selected_alpn_protocol() == "h2"
            self.exchange(None)
        else:
            super().handle()

    def do_GET(self):
        assert self.path == "/request-0"
        assert self.headers.get("Upgrade") == "h2c"
        self.close_connection = True
        upgrade = self.headers["HTTP2-Settings"]
        previous = selected(base64.urlsafe_b64decode(upgrade + "=" * (-len(upgrade) % 4)))
        self.send_response_only(101)
        self.send_header("Connection", "Upgrade")
        self.send_header("Upgrade", "h2c")
        self.end_headers()
        self.exchange(previous)

    def exchange(self, upgrade):
        self.wfile.write(frame(4, 0, 0))
        assert self.rfile.read(24) == b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
        payload = self.read_frame()
        assert payload[:3] == (4, 0, 0)
        settings = selected(payload[-1])
        self.server.observed.append(("settings", settings))
        if upgrade is not None:
            self.server.observed.append(("upgrade", upgrade))
        self.wfile.write(frame(4, 1, 0))
        stream = 1 if upgrade is not None else None
        credit = None
        while stream is None or credit is None:
            kind, _, ident, data = self.read_frame()
            if kind == 8 and ident == 0:
                credit = int.from_bytes(data, "big") + 65535
            if kind == 1:
                assert stream is None and ident == 1
                stream = ident
        self.server.observed.append(("credit", credit))
        # An actual frame larger than the HTTP/2 default needs the advertised
        # frame limit and a sufficient stream window to be usable by the peer.
        length = min(settings.get(4, 65535), settings.get(5, 16384), 32768)
        response = b"a" + b"b" * (length - 2) + b"z"
        headers = table_update(settings.get(1, 4096)) + b"\x88"
        self.wfile.write(frame(1, 4, stream, headers) + frame(0, 1, stream, response))
        # Closing directly after END_STREAM can race OpenJDK's delivery.
        self.server.finished.wait(1)

    def read_frame(self):
        header = self.rfile.read(9)
        assert len(header) == 9
        return header[3], header[4], int.from_bytes(header[5:], "big"), self.rfile.read(int.from_bytes(header[:3], "big"))


args = sys.argv[1:]
with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Peer) as server:
    server.observed = []
    server.finished = threading.Event()
    scheme = "http"
    if args[0] == "--tls":
        _, cert, key, *args = args
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        context.set_alpn_protocols(["h2"])
        server.socket = context.wrap_socket(server.socket, server_side=True)
        scheme = "https"
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        result = subprocess.run(args + [f"{scheme}://127.0.0.1:{server.server_port}"], timeout=45)
    finally:
        server.finished.set()
        server.shutdown()
    for label, value in server.observed:
        print(f"{label} {value}")
    assert len(server.observed) == (2 if scheme == "https" else 3)
    raise SystemExit(result.returncode)
