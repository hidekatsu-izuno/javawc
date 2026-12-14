"""Record WebSocket request cookies and deliver Set-Cookie on upgrades and failures."""
import base64
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import ssl
import subprocess
import sys
from threading import Thread


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        self.server.seen.append((self.path, self.headers.get_all("Cookie")))
        if self.path == "/reject":
            self.send_response_only(403)
            self.send_header("Content-Length", "0")
        else:
            key = self.headers["Sec-WebSocket-Key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
            accept = base64.b64encode(hashlib.sha1(key.encode()).digest()).decode()
            self.send_response_only(101)
            self.send_header("Upgrade", "websocket")
            self.send_header("Connection", "Upgrade")
            self.send_header("Sec-WebSocket-Accept", accept)
            self.send_header("Sec-WebSocket-Protocol", "probe")
        self.send_header("Set-Cookie", "sid=42; Path=/")
        self.end_headers()
        self.close_connection = True

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.seen = []
    command = sys.argv[1:]
    args = [str(server.server_port)]
    if command[0] == "--tls":
        _, cert, key, *command = command
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert, key)
        server.socket = context.wrap_socket(server.socket, server_side=True)
        args.append("tls")
    Thread(target=server.serve_forever, args=(0.05,), daemon=True).start()
    try:
        subprocess.run([*command, *args], check=True, timeout=240)
    finally:
        server.shutdown()
    print(server.seen)
