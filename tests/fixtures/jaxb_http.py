"""Compare requests observed at the peer, independent of XML formatting."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import subprocess
import sys
from threading import Thread
from xml.etree import ElementTree as ET


class Handler(BaseHTTPRequestHandler):
    def reply(self, text):
        root = ET.Element("entry")
        ET.SubElement(root, "text").text = text
        data = ET.tostring(root, encoding="utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/xml")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.server.events.append(("GET", self.path))
        self.reply("東京 & <X>")

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        entry = ET.fromstring(body)
        text = entry.findtext("text")
        self.server.events.append(("POST", self.path, self.headers.get_content_type(), entry.tag, text))
        self.reply("received " + text)

    def log_message(self, *args):
        pass


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.events = []
    thread = Thread(target=server.serve_forever, args=(0.05,), daemon=True)
    thread.start()
    try:
        subprocess.run([*sys.argv[1:], str(server.server_port)], check=True, timeout=60)
    finally:
        server.shutdown()
        thread.join()
    for event in server.events:
        print(event)
    for path in ["/input", "/source", "/sax"]:
        assert server.events.count(("GET", path)) == 1
    assert ("POST", "/submit", "application/xml", "entry", "東京 & <X>") in server.events
