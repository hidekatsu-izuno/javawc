"""Compare redirect policies for two loopback ports."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ssl
import subprocess
import sys
import time
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        payload = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        if self.path == "/stall":
            time.sleep(1)
            return
        if self.path.endswith("/protected"):
            if self.headers.get("Proxy-Authorization") != "Basic cHJveHk6dGVzdA==":
                self.send_response(407)
                self.send_header("Proxy-Authenticate", 'Basic realm="forward"')
                body = b""
            elif self.path.startswith("http://origin.invalid/") and self.headers.get("Authorization") != "Basic b3JpZ2luOnRlc3Q=":
                self.send_response(401)
                self.send_header("WWW-Authenticate", 'Basic realm="server"')
                body = b""
            else:
                self.send_response(200)
                body = payload + b"/" + str("Authorization" in self.headers).encode()
        elif self.path == "http://origin.invalid/start":
            self.send_response(307)
            self.send_header("Location", "http://target.invalid/finish?q=1")
            body = b""
        elif self.path == "http://target.invalid/finish?q=1":
            self.send_response(200)
            body = (self.path + "|" + self.headers["Host"]).encode()
        elif self.path == "/echo":
            self.send_response(200)
            names = ["Proxy-Authorization", "X-Test", "Referer", "Origin", "Authorization", "Cookie", "Cookie2"]
            present = ",".join(name for name in names if name in self.headers)
            body = self.command.encode() + b"/" + payload + b"/" + present.encode()
        else:
            _, dest, status = self.path.split("/")
            self.send_response(int(status))
            target = second if dest == "other" else first
            self.send_header("Location", f"http://127.0.0.1:{target.server_port}/echo")
            body = b""
        self.send_header("Connection", "close")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_CONNECT(self):
        if self.server is second and self.headers.get("Proxy-Authorization") != "Basic cHJveHk6dGVzdA==":
            self.send_response(407)
            self.send_header("Proxy-Authenticate", 'Basic realm="tunnel"')
            self.send_header("Connection", "close")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "127.0.0.1:8443":
            self.send_response(200, "Connection established")
            self.end_headers()
            self.wfile.flush()
            with context.wrap_socket(self.connection, server_side=True) as tunnel:
                Handler(tunnel, self.client_address, self.server)
            self.close_connection = True
            return
        self.server.connect_target = self.path
        self.send_response(403)
        self.send_header("Content-Length", "0")
        self.end_headers()

    do_POST = do_GET

    def log_message(self, *args):
        pass


context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(sys.argv[1], sys.argv[2])
with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as first, \
     ThreadingHTTPServer(("127.0.0.1", 0), Handler) as second:
    for server in (first, second):
        Thread(target=server.serve_forever, daemon=True).start()
    try:
        subprocess.run([*sys.argv[3:], str(first.server_port), str(second.server_port)], check=True, timeout=90)
        assert first.connect_target == "tunnel.invalid:443"
    finally:
        first.shutdown()
        second.shutdown()
