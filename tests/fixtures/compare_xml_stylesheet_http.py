"""Compare XSLT results and requests, including denied protocol lists."""
import pathlib
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

java, cli, work = sys.argv[1:]
root = pathlib.Path(work)
files = {"/" + path.relative_to(root / "data").as_posix(): path.read_bytes()
         for path in (root / "data").rglob("*") if path.is_file()}
requests = []


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        requests.append(self.path)
        if self.path not in files:
            self.send_error(404)
            return
        data = files[self.path]
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


def run(cmd, url):
    requests.clear()
    output = subprocess.check_output([*cmd, url, "http"], timeout=60, text=True)
    return output, requests.copy()


with HTTPServer(("127.0.0.1", 0), Handler) as server:
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        host = f"http://127.0.0.1:{server.server_port}"
        guest = [cli, "run", root / "app.wasm", "--"]
        url = host + "/main.xsl"
        expected = run([java, "-jar", root / "app.jar"], url)
        actual = run(guest, url)
        if expected != actual:
            raise SystemExit(f"{host}\nOpenJDK {expected}\njavawc {actual}")
        print("PASS XSLT HTTP results and requests")

        # Wasm intentionally disallows remote JARs even when JAXP permits HTTP.
        denied = "".join(
            f"{kind}[{policy}]=javax.xml.transform.{error}\n"
            for policy in ("", "jar:http", "http")
            for kind, error in (("include", "TransformerConfigurationException"),
                                ("import", "TransformerConfigurationException"),
                                ("document", "TransformerException"))
        )
        remote = run(guest, "jar:" + host + "/lib.jar!/main.xsl")
        if remote != (denied, []):
            raise SystemExit(f"Unexpected remote JAR access or exception: {remote}")
        print("PASS XSLT remote JAR denied without HTTP requests")
    finally:
        server.shutdown()
        thread.join()
