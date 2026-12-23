"""Run a Java HTTP probe against a temporary loopback HTTP server."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Event, Thread


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/header-views":
            # Omit the generated Date so send and sendAsync can compare snapshots.
            self.send_response_only(200)
            self.send_header("X-Multi", "first, comma")
            self.send_header("x-mULTI", "second")
            self.send_header("X-Number", "17")
            self.send_header("X-Received", "|".join(self.headers.get_all("X-Item", [])))
            self.send_header("X-Replaced", "|".join(self.headers.get_all("X-Change", [])))
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path.startswith("/first/") or self.path == "/echo":
            length = self.headers.get("Content-Length")
            payload = self.rfile.read(int(length or 0))
            if self.path == "/echo":
                self.send_response(200)
                body = f"{self.command}/{length}/{self.headers.get('X-B')}/".encode() + payload
            else:
                self.send_response(int(self.path.split("/")[2]))
                self.send_header("Location", "/echo")
                body = b""
            self.send_header("Connection", "close")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path == "/redirect-limit/challenge":
            self.send_response(302)
            self.send_header("Location", "/redirect-limit/credentials")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "/redirect-limit/credentials":
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Basic realm="test"')
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path.startswith("/redirect-limit/"):
            left = int(self.path.rsplit("/", 1)[1])
            self.send_response(302 if left else 200)
            if left:
                self.send_header("Location", f"/redirect-limit/{left - 1}")
            self.send_header("Content-Length", "1")
            self.end_headers()
            self.wfile.write(b"x")
            return
        if self.path.startswith("/redirect-address/"):
            host = f"127.0.0.1:{self.server.server_port}"
            locations = {
                "/redirect-address/absolute": f"http://viewer@{host}/redirect-address/result?x=1#tail",
                "/redirect-address/network": f"//viewer@{host}/redirect-address/result?x=2#tail",
                "/redirect-address/relative": "result?x=3#tail",
                "/redirect-address/multi": f"http://viewer@{host}/redirect-address/relative",
            }
            if self.path in locations:
                self.send_response(302)
                self.send_header("Location", locations[self.path])
                body = b""
            else:
                self.send_response(200)
                body = (f"{self.path}|{self.headers.get('Host') == host}|"
                        f"{'Authorization' in self.headers}").encode()
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path in ("/url-header-map", "/url-header-map/empty"):
            body = b"" if self.path.endswith("/empty") else b"ok"
            self.send_response(200)
            for value in self.headers.get_all("X-Probe", []):
                self.send_header("X-Received", value)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.startswith("/size/"):
            self.close_connection = True
            name = self.path.split("/")[-1]
            # 47 for the status line, 47 for Content-Length, 35 + n
            # while parsing the last field (including its colon and space).
            status = b"HTTP/1.1 200 OK"
            body = b"ok"
            field = b"X: " + b"a" * (16 if name == "over" else 15)
            if name == "duplicate":
                field = b"X: a\r\nX: b"
            elif name == "reason":
                status += b"!" * 100
            elif name == "interim":
                self.wfile.write(b"HTTP/1.1 103 Early Hints\r\nX: a\r\n\r\n")
            elif name == "redirect":
                status = b"HTTP/1.1 302 Go"
                field = b"Location: /size/over"
            elif name == "body":
                body = b"z" * 4096
                field = b"X: ok"
            self.wfile.write(status + b"\r\nContent-Length: " + str(len(body)).encode()
                             + b"\r\n" + field + b"\r\n\r\n" + body)
            return
        if self.headers.get("X-WS-Test"):
            host = self.headers["Host"]
            if host == f"127.0.0.1:{self.server.server_port}":
                host = "loopback"
            self.send_response(400)
            self.send_header("X-Observed", "|".join([
                self.path, host, self.headers["X-WS-Test"],
                self.headers["Sec-WebSocket-Protocol"], self.headers["Upgrade"].lower()
            ]))
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.headers.get("X-Target") == "echo":
            host = f"127.0.0.1:{self.server.server_port}"
            if self.path in ("/target-relative", "/target-other"):
                self.send_response(302)
                prefix = "" if self.path == "/target-relative" else f"http://second@{host}"
                self.send_header("Location", prefix + "/next?#fragment")
                body = b""
            else:
                self.send_response(200)
                body = (f"{self.path}|{self.headers.get('Host') == host}|"
                        f"{'Authorization' in self.headers}|{'Cookie' in self.headers}").encode()
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path == "/auth-failure":
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Basic realm="test"')
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "/charset":
            body = {
                "utf8": b"A\xed\xa0\x80B\xf0\x9f\x98\x80\xe2\x82",
                "utf16": b"\x00A\xd8\x00\x00B\x00C",
                "bom": b"\xef\xbb\xbfabc",
                "cesu": b"\xed\xa0\xbd\xed\xb8\x80",
            }.get(self.headers.get("X-Sample"), b"\x80\xc3\xa9\n")
            self.send_response(200)
            if "X-Parameters" in self.headers:
                self.send_header("Content-Type", "text/plain; " + self.headers["X-Parameters"])
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.startswith("/strict-post/"):
            body = self.rfile.read(int(self.headers.get("Content-Length", "0"))).decode("ascii")
            status = self.path.rsplit("/", 1)[1]
            self.send_response(200 if status == "result" else int(status))
            if status != "result":
                self.send_header("Location", "/strict-post/result")
            self.send_header("X-Observed", f"{self.command}|{body}|{self.headers.get('X-Test', 'missing')}")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path in ("/agent", "/agent-redirect"):
            self.rfile.read(int(self.headers.get("Content-Length", "0")))
            redirect = self.path == "/agent-redirect"
            self.send_response(302 if redirect else 200)
            if redirect:
                self.send_header("Location", "/agent")
            self.send_header("X-Agent", "|".join(self.headers.get_all("User-Agent", ["absent"])))
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "/conditional":
            self.send_response(200)
            self.send_header("X-Conditional", self.headers.get("If-Modified-Since", "missing"))
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "/either/release":
            self.server.release_slow.set()
        if self.path == "/either/slow" and not self.server.release_slow.wait(10):
            self.send_error(504)
            return
        if self.path == "/both/left" and not self.server.right_sent.wait(5):
            self.send_error(504)
            return
        locations = {
            "/redirect-target/network": [f"//127.0.0.1:0{self.server.server_port}/received?network"],
            "/redirect-target/absolute": [f"http://127.0.0.1:0{self.server.server_port}/received?absolute"],
            "/redirect-target/chain": ["dots"],
            "/redirect-target/duplicate": ["/first", "/last"],
            "/redirect-target/slashes": ["child//next?x=//"],
            "/redirect-target/query": ["?query=here"],
            "/redirect-target/dots": ["child//../next#part"],
            "/redirect-target/percent": ["../literal%Q0?tail=%"],
            "/redirect-target/fragment": ["/visible#ignored%"],
            "/redirect-target/scheme-relative": ["hTtP:child//next?q=1"],
            "/redirect-target/scheme-absolute": ["http:/sibling"],
            "/redirect-target/scheme-query": ["http:?new"],
            "/redirect-target/see-other": ["/redirect-target/received"],
            "/redirect-target/temporary": ["/redirect-target/received"],
        }
        # A 307 preserves the POST through a derived URI. A subsequent 303
        # changes it to GET so a fragment-only redirect terminates naturally.
        if self.command == "POST":
            locations.update({
                "/redirect-target/repeat": ["loop#anchor"],
                "/redirect-target/loop": ["#anchor"],
                "/redirect-target/reparse": [
                    f"http://127.0.0.1:0{self.server.server_port}/redirect-target/reparse#anchor"
                ],
            })
        if self.command == "POST" and self.path == "/redirect-target/empty?keep":
            locations[self.path] = [""]
        if self.path in locations:
            self.rfile.read(int(self.headers.get("Content-Length", "0")))
            self.send_response({"/redirect-target/repeat": 307,
                                "/redirect-target/loop": 303,
                                "/redirect-target/reparse": 303,
                                "/redirect-target/see-other": 303,
                                "/redirect-target/temporary": 307}.get(self.path, 302))
            # This HTTP/1.0 handler closes each connection. Announce that
            # before a redirect or a non-replayable POST can reuse the socket.
            self.send_header("Connection", "close")
            for location in locations[self.path]:
                self.send_header("Location", location)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path.startswith("/redirect-test/"):
            key = self.path.split("/")[-1]
            if key.isdigit():
                self.send_response(int(key))
            else:
                self.send_response(302)
                if key == "extended":
                    self.send_header("X-Bytes", "\x80\x9f\xa0\xe9\xff")
                self.send_header("Location", {
                    "escape": "/broken%Q0",
                    "space": "bad path",
                    "scheme": "1bad:scheme",
                    "fragment": "/a#b#c",
                    "bracket": "/a[b",
                    "query": "/a?x=bad value",
                    "extended": "/café",
                    "latin": "/café%ZZ",
                    "valid": "../done?x=%2F#fragment",
                    "changed": f"http://user@127.0.0.1:{self.server.server_port}/start",
                    "no-authority": "http:/path",
                    "no-host": "https:/path",
                    "empty-host": "http://:80/path",
                    "bad-port": "//127.0.0.1:abc/path",
                    "large-port": "//127.0.0.1:99999/path",
                    "other-scheme": "file:///path",
                }[key])
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "/history":
            self.rfile.read(int(self.headers.get("Content-Length", "0")))
            self.send_response(307)
            self.send_header("Location", "/start")
            body = b""
        elif self.path == "/start":
            self.rfile.read(int(self.headers.get("Content-Length", "0")))
            self.send_response(302)
            self.send_header("Location", "/done")
            self.send_header("Set-Cookie", "stage=next")
            body = b""
        else:
            self.send_response(200)
            content = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            body = f"{self.path}/{self.headers.get('Cookie')}/".encode() + content
        if self.path in ("/history", "/start", "/done"):
            if self.headers.get("X-Mixed"):
                self.send_header("X-Received-Origin", self.headers.get("Origin", "absent"))
                self.send_header("X-Received-Mixed", ",".join(self.headers.get_all("X-Mixed")))
            self.send_header("Connection", "close")
        if self.path == "/bytes" or self.path.startswith(("/redirect-target/", "/received?", "/first", "/last")):
            self.send_header("Connection", "close")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
        if self.path == "/both/right":
            self.server.right_sent.set()

    do_POST = do_PUT = do_DELETE = do_GET

    def do_HEAD(self):
        self.send_response(200)
        self.send_header("Content-Length", "123")
        self.send_header("X-Method", self.command)
        self.end_headers()

    def do_PATCH(self):
        content = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        body = f"{self.command}/{self.headers.get('Content-Length')}/".encode() + content
        self.send_response(200)
        if self.path == "/bytes":
            self.send_header("Connection", "close")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_connect = do_Connect = do_pAtCh = do_PATCH


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.right_sent = Event()
        server.release_slow = Event()
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            result = subprocess.run([*sys.argv[1:], str(server.server_port)])
        finally:
            server.shutdown()
    sys.exit(result.returncode)
