"""Accept TCP connections and stall either the TLS handshake or HTTP response."""
from socketserver import BaseRequestHandler, ThreadingTCPServer
import subprocess
import sys
from threading import Thread


class Stall(BaseRequestHandler):
    def handle(self):
        self.request.settimeout(10)
        while self.request.recv(4096):
            pass


with ThreadingTCPServer(("127.0.0.1", 0), Stall) as server:
    server.daemon_threads = True
    thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
    thread.start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_address[1])], check=True, timeout=35)
    finally:
        server.shutdown()
        thread.join()
