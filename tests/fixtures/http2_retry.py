"""Use a loopback peer to observe HTTP/2 retries before and after a response head."""
from socketserver import StreamRequestHandler, ThreadingTCPServer
import ssl
import subprocess
import sys
from threading import Lock, Thread


def frame(kind, flags, stream, data=b""):
    return len(data).to_bytes(3, "big") + bytes((kind, flags)) + stream.to_bytes(4, "big") + data


def respond(stream, body):
    return frame(1, 4, stream, b"\x88") + frame(0, 1, stream, body)


class Peer(StreamRequestHandler):
    def handle(self):
        try:
            self.exchange()
        except (ConnectionError, TimeoutError, ssl.SSLError):
            pass

    def exchange(self):
        self.uploads = {}
        self.connection.settimeout(8)
        tls = isinstance(self.connection, ssl.SSLSocket)
        if not tls:
            request = self.rfile.readline()
            if not request:
                return
            length = 0
            while (line := self.rfile.readline()) != b"\r\n":
                if not line:
                    return
                if line.lower().startswith(b"content-length:"):
                    length = int(line.split(b":", 1)[1])
            body = self.rfile.read(length)
            self.wfile.write(b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: h2c\r\n\r\n")
        self.wfile.write(frame(4, 0, 0))
        if self.rfile.read(24) != b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n":
            return
        if not tls:
            self.request_frame(1, body)
        while (header := self.rfile.read(9)):
            data = self.rfile.read(int.from_bytes(header[:3], "big"))
            kind, flags, stream = header[3], header[4], int.from_bytes(header[5:], "big")
            if kind == 4 and not flags:
                self.wfile.write(frame(4, 1, 0))
            elif kind == 1:
                self.request_frame(stream)
            elif kind == 0 and stream in self.uploads:
                self.uploads[stream].extend(data)
                if flags & 1:
                    self.acknowledge_upload(stream, bytes(self.uploads.pop(stream)))

    def request_frame(self, stream, body=None):
        with self.server.lock:
            self.server.wire.append(stream)
            index = len(self.server.wire)
        if self.server.mode.startswith("pooled"):
            if index == 1:
                self.wfile.write(respond(stream, b"ready"))
                return
            index -= 1
        if index == 1 or "repeat" in self.server.mode:
            if "goaway" in self.server.mode:
                self.wfile.write(frame(7, 0, 0, (stream - 2 if stream > 1 else 0).to_bytes(4, "big") + bytes(4)))
            else:
                if "after-head" in self.server.mode:
                    self.wfile.write(frame(1, 4, stream, b"\x88") + frame(0, 0, stream, b"part"))
                self.wfile.write(frame(3, 0, stream, b"\x00\x00\x00\x07"))  # REFUSED_STREAM
        elif "post" in self.server.mode:
            if body is None:
                self.uploads[stream] = bytearray()
            else:
                self.acknowledge_upload(stream, body)
        else:
            self.wfile.write(respond(stream, b"retried"))

    def acknowledge_upload(self, stream, body):
        self.wfile.write(respond(stream, b"retried " + body))


mode, *command = sys.argv[1:]
scheme = "http"
with ThreadingTCPServer(("127.0.0.1", 0), Peer) as server:
    server.daemon_threads = True
    if command[0] == "--tls":
        _, certificate, key, *command = command
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(certificate, key)
        context.set_alpn_protocols(["h2"])
        server.socket = context.wrap_socket(server.socket, server_side=True)
        scheme = "https"
    server.mode = mode
    server.lock = Lock()
    server.wire = []
    Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
    try:
        address = f"{scheme}://127.0.0.1:{server.server_address[1]}/request"
        subprocess.run([*command, mode, address], check=True, timeout=15)
        print("wire", server.wire)
    finally:
        server.shutdown()
