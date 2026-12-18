"""Loopback SOCKS proxy that terminates the test HTTP/TLS exchange locally."""
import http.server
import socket
import socketserver
import ssl
import subprocess
import sys
import threading


class Origin(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/redirect":
            self.send_response(307)
            self.send_header("Location", "http://127.0.0.1:8181/finish")
            body = b""
        else:
            self.send_response(200)
            payload = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            body = ("|".join([self.command, self.path, self.headers["Host"],
                              str("Proxy-Authorization" in self.headers)])).encode() + b"|" + payload
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    do_POST = do_GET

    def log_message(self, *args):
        pass


class ProxyServer(socketserver.ThreadingTCPServer):
    def handle_error(self, request, client_address):
        self.failed = True
        super().handle_error(request, client_address)


class Socks(socketserver.StreamRequestHandler):
    rbufsize = 0

    def take(self, size):
        data = self.request.recv(size, socket.MSG_WAITALL)
        if len(data) != size:
            raise EOFError()
        return data

    def field(self):
        return self.take(self.take(1)[0])

    def handle(self):
        self.request.settimeout(35)
        assert self.take(1) == b"\x05"
        offered = self.field()
        if method == 4:
            case = len(seen)
            seen.append(case)
            if case == 16:
                self.request.sendall(bytes([5, 2]))
                # A thrown callback must never send fallback credentials.
                if self.request.recv(1):
                    self.server.failed = True
            elif case < 4:
                self.request.sendall(bytes([0, 91]))
                assert self.take(8) == bytes([4, 1, 31, 245, 127, 0, 0, 1])
                name = bytearray()
                while (byte := self.take(1)) != b"\0":
                    name.extend(byte)
                print("v4", name.decode(), flush=True)
                self.request.sendall(bytes([0, 90 + case, 0, 0, 0, 0, 0, 0]))
                if case == 0:
                    Origin(self.request, self.client_address, self.server)
            elif case < 6 or case == 17:
                self.request.sendall(bytes([5, 2]))
                assert self.take(1) == b"\x01"
                print("fallback", self.field().decode(), flush=True)
                assert self.field() == b""
                self.request.sendall(bytes([1, int(case == 5)]))
                if case in (4, 17):
                    self.take(10)
                    self.request.sendall(bytes([5, 0, 0, 1, 127, 0, 0, 1, 0, 80]))
                    Origin(self.request, self.client_address, self.server)
            elif case < 8:
                self.request.sendall(bytes([5, 255 if case == 6 else 3]))
            else:
                self.request.sendall(bytes([5, 0]))
                self.take(10)
                self.request.sendall(bytes([5, case - 7, 0, 1, 127, 0, 0, 1, 0, 80]))
            return
        assert method in offered
        self.request.sendall(bytes([5, method]))
        if method == 2:
            assert self.take(1) == b"\x01"
            assert self.field() == b"a:b" and self.field() == b"s\xebcret"
            self.request.sendall(b"\x01\x00")
        assert self.take(3) == bytes([5, 1, 0])
        kind = self.take(1)[0]
        if kind == 3:
            host = self.field().decode()
        else:
            host = socket.inet_ntop(socket.AF_INET if kind == 1 else socket.AF_INET6,
                                    self.take(4 if kind == 1 else 16))
        port = int.from_bytes(self.take(2), "big")
        assert host == {8182: "::1", 8183: "unresolved.invalid"}.get(port, "127.0.0.1")
        seen.append(port)
        self.request.sendall(bytes([5, 5 if port == 8185 else 0, 0, 1, 127, 0, 0, 1, 0, 80]))
        if port == 8185:
            return
        if port == 8443:
            with context.wrap_socket(self.request, server_side=True) as tls:
                Origin(tls, self.client_address, self.server)
        else:
            Origin(self.request, self.client_address, self.server)


method = int(sys.argv[1])
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(sys.argv[2], sys.argv[3])
seen = []
with ProxyServer(("127.0.0.1", 0), Socks) as proxy:
    proxy.failed = False
    threading.Thread(target=proxy.serve_forever, daemon=True).start()
    try:
        args = [*sys.argv[4:], str(proxy.server_address[1])]
        if method == 4:
            args.append("compat")
        subprocess.run(args, check=True, timeout=90)
        expected = list(range(18)) if method == 4 else [8181, 8182, 8183, 8184, 8181, 8443, 8185]
        assert seen == expected, seen
    finally:
        proxy.shutdown()
assert not proxy.failed
