"""Compare context.xml behavior in Tomcat and a compiled WAR."""
import http.client
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

work, mode, cp, cli = sys.argv[1:]
base = Path(work) / ("server-" + mode)
(base / "webapps").mkdir(parents=True)


def request(port, redirect=False, http10=False, cookie=None):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    if http10:
        conn._http_vsn = 10
        conn._http_vsn_str = "HTTP/1.0"
    headers = {"Host": "example.test:8080"}
    if cookie:
        headers["Cookie"] = cookie
    try:
        conn.request("GET", "/site/go/start" + ("?redirect=yes" if redirect else ""), headers=headers)
        response = conn.getresponse()
        return response.status, response.getheader("Location"), response.getheader("Set-Cookie"), response.read()
    finally:
        conn.close()


def check(port):
    path = "next?view=full#top"
    for http10 in (False, True):
        status, location, _, _ = request(port, True, http10)
        expected = ("http://example.test:8080/site/go/" if http10 or mode == "false" else "") + path
        assert (status, location) == (302, expected), (mode, http10, status, location, expected)
    status, _, cookie, body = request(port)
    params = b"war:war:null:" if mode == "default" else b"war:container:a&b:"
    assert status == 200 and body == params + b"true", (mode, status, body)
    if mode == "true":
        assert cookie is None, cookie
        return
    pair, *attrs = cookie.split("; ")
    expected = ("APPID", {"Path=/original", "HttpOnly"}) if mode == "default" else (
        "SITEID", {"Path=/site/", "Domain=example.test"})
    assert (pair.split("=")[0], set(attrs)) == expected, (mode, cookie)
    assert request(port, cookie=pair)[3] == params + b"false"


def run(command):
    with tempfile.TemporaryFile() as log:
        proc = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT)
        try:
            end = time.monotonic() + 60
            while proc.poll() is None and time.monotonic() < end:
                match = re.search(rb"Serving HTTP on http://127.0.0.1:(\d+)/", os.pread(log.fileno(), log.tell(), 0))
                if match:
                    check(int(match[1]))
                    print("PASS", command[0], mode)
                    return
                time.sleep(0.1)
            raise RuntimeError(os.pread(log.fileno(), log.tell(), 0)[-2000:])
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()


run(["java", "-cp", cp, "ServletReferenceServer", base, f"{work}/{mode}.war", "--context-path", "/site"])
run([cli, "serve", "--listen", "127.0.0.1:0", "--context-path", "/site", f"{work}/{mode}.wasm"])
