"""Compare context.xml behavior in Tomcat and a compiled WAR."""
import html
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


def request(port, redirect=False, http10=False, cookie=None, resources=False, *, path="/site/go/start", method="GET"):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    if http10:
        conn._http_vsn = 10
        conn._http_vsn_str = "HTTP/1.0"
    headers = {"Host": "example.test:8080"}
    if cookie:
        headers["Cookie"] = cookie
    try:
        query = "?resources=yes" if resources else f"?redirect={redirect}" if redirect else ""
        conn.request(method, path + query, headers=headers)
        response = conn.getresponse()
        return response.status, response.getheader("Location"), response.getheader("Set-Cookie"), response.read()
    finally:
        conn.close()


def redirect_note(location):
    if mode != "true":
        return ""
    escaped = html.escape(location).replace("&#x27;", "&#39;").replace("/", "&#47;")
    return f'<html><body><p>Redirecting to <a href="{escaped}">{escaped}</a></p></body></html>'


def check(port):
    status, _, _, body = request(port, resources=True)
    relative = b"malformed:-1" if mode == "true" else b"true:65"
    assert status == 200 and body.splitlines() == [relative, b"true:65", b"rejected"], (mode, status, body)
    path = "next?view=full&name=O'Neil#top"
    for http10 in (False, True):
        origin = "http://example.test:8080" if http10 or mode == "false" else ""
        for directory in ("/site/assets", "/site/assets/sub%20folder"):
            query = "?a=one%20two&b=3"
            target = origin + directory + "/" + query
            for method in ("GET", "HEAD", "POST"):
                status, location, _, body = request(port, http10=http10, path=directory + query, method=method)
                payload = b"" if method == "HEAD" else redirect_note(target).encode()
                assert (status, location, body) == (302, target, payload), (
                    mode, http10, directory, method, status, location, body, target, payload)
        expected = ("http://example.test:8080/site/go/" if http10 or mode == "false" else "") + path
        note = redirect_note(expected)
        for action, code, payload in (("yes", 302, note.encode()), ("keep", 307, b"original"),
                                      ("stream", 303, note.encode("utf-16be"))):
            status, location, _, body = request(port, action, http10)
            assert (status, location, body) == (code, expected, payload), (
                mode, http10, action, status, location, body, expected, payload)
        for action in ("above-clear", "above-keep"):
            status, location, _, body = request(port, action, http10)
            absolute = http10 or mode == "false"
            target = None if absolute else "../../../outside"
            payload = b"original" if action == "above-keep" else redirect_note(target).encode() if target else b""
            assert (status, location, body) == (404 if absolute else 307, target, payload), (
                mode, http10, action, status, location, body)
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
                    print("PASS", command[0], mode, command[-1])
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
run([cli, "run", "--listen", "127.0.0.1:0", "--context-path", "/site", f"{work}/{mode}.wasm"])
run([cli, "run", "--listen", "127.0.0.1:0", "--context-path", "/site", f"{work}/{mode}.component.wasm"])
