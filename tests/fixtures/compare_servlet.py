"""Compare WAR responses with Tomcat using isolated loopback servers."""
import base64
import contextlib
import hashlib
import json
import http.client
from email.utils import parsedate_to_datetime
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time


@contextlib.contextmanager
def server(command):
    with tempfile.TemporaryFile() as log:
        process = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT)
        try:
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline and process.poll() is None:
                output = os.pread(log.fileno(), log.tell(), 0)
                match = re.search(rb"Serving HTTP on http://127.0.0.1:(\d+)/", output)
                if match:
                    yield int(match[1])
                    return
                time.sleep(0.1)
            log.seek(0)
            raise RuntimeError(log.read().decode(errors="replace"))
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def request(port, method, path):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        if path == "/temporary/resume":
            time.sleep(1.1)
            path = "/temporary"
        if roles_probe:
            target, user = path
            headers = {}
            if user is not None:
                auth = base64.b64encode((user + ":fixture").encode()).decode()
                headers["Authorization"] = "Basic " + auth
            connection.request(method, target, headers=headers)
        elif options == ["--locales"]:
            target, *fields = path
            connection.putrequest(method, target)
            for field in fields:
                connection.putheader("Accept-Language", field)
            connection.endheaders()
        elif options == ["--parameters"]:
            connection.request(method, path + "?first=1&item=query&item=%C3%A9",
                               body=b"item=form&third=3&item=%C3%A9",
                               headers={"Content-Type": "application/x-www-form-urlencoded"})
        else:
            connection.request(method, path + "?x=42", body=b"")
        reply = connection.getresponse()
        # Containers render different default error pages for private WAR entries.
        if path in private_paths:
            if reply.status != 404:
                raise AssertionError(f"{path} returned HTTP {reply.status}, expected 404")
            reply.read()
            return (reply.status,)
        try:
            body = reply.read()
            complete = True
        except http.client.IncompleteRead as error:
            body = error.partial
            complete = False
        if roles_probe:
            # Compare custom success bodies, not container-specific error pages.
            return (reply.status, body if reply.status == 200 else None)
        reusable = False
        if complete and not reply.will_close:
            original = connection.sock
            try:
                connection.request("GET", "/ok")
                check = connection.getresponse()
                reusable = connection.sock is original and check.read() == b"ok\n"
            except (OSError, http.client.IncompleteRead):
                pass
        retry = reply.getheader("Retry-After")
        if retry and options == ["--unavailable"]:
            remaining = parsedate_to_datetime(retry).timestamp() - time.time()
            seconds = {"/temporary": 1, "/retry": 1, "/lazy": 30}[path]
            if not seconds - 5 <= remaining <= seconds + 1:
                raise AssertionError((path, retry, remaining))
        return (reply.status, reply.getheader("X-Original"), reply.getheader("X-Page"),
                reply.getheader("Content-Type"), reply.getheader("Content-Length"),
                reply.getheader("Connection"), body, complete, reusable, retry is not None)
    finally:
        connection.close()


work, classpath, cli, *options = sys.argv[1:]
roles_probe = options in (["--declare-roles"], ["--legacy-roles"])
private_paths = ()
root = pathlib.Path(work)
paths = ["/servlet/" + variant for variant in [
    "empty", "explicit-zero", "writer", "stream", "fixed", "closed", "already-error", "page-throw",
    "precommit/page-throw-empty", "precommit/status/page-throw", "precommit/page-throw",
    "precommit/fixed", "precommit", "precommit-stream", "precommit-empty",
    "precommit-error", "precommit-sent-error", "precommit-send-only",
]] + ["/filter/writer", "/filter/stream", "/ok"]
paths += [f"/status/{code}" for code in (400, 404, 408, 409, 411, 413, 414, 418, 500, 501, 502, 503)]
cases = [(method, path) for method in ("POST", "HEAD") for path in paths]
if options == ["--locales"]:
    ten = "ar;q=0.1,en,zh-Hant-TW,fr,de,it,es,ja,ko,pt"
    cases = [("GET", fields) for fields in (
        ("/locale", "fr-CA,ja;q=0.9,en;q=0.5"),
        ("/locale", ten),
        ("/locale", ten + ",nl,pl"),
        ("/locale?enumeration", ten, "nl,pl"),
        ("/locale?wrapper", ten + ",nl;q=0.2"),
        ("/locale?override", ten + ",nl"),
        ("/locale", "fr;q=0,de;q=bogus," + ten),
        ("/locale", "en," * 10 + "ja"),
        ("/locale", "zh-Hans-CN,es-419,he-IL,*"),
        ("/locale", "de;q=0.4501,en;q=0.4509,fr;q=1.1,id;q=0.8"),
        ("/locale", "fr en;q=0.2,ja;q=0.5"),
        ("/locale", "es\tfr  de ; q = 0.3,ja;q=0.4"),
        ("/locale", "fr;q=0.3 en,ja,ko;q=0.9,es/pt"),
        ("/locale", "ja;q=0.1", "ko;q=0.1", "en,fr"),
        ("/locale", "fr;q=0,es;q=bad"),
        ("/locale",),
        ("/locale", "en-US-posix,en-GB-oed,ja-JP-u-ca-japanese"),
    )]

if options == ["--parameters"]:
    cases = [("POST", "/params/" + variant) for variant in (
        "utf8", "latin", "default", "forward", "async", "forward-original", "forward-supplied", "shared",
        "raw-latin", "raw-utf8", "raw-default", "raw-sjis",
    )]

if options == ["--libraries"]:
    private_paths = ("/WEB-INF/classes/ServletLibraryProbe.class", "/WEB-INF/lib/direct.jar")
    cases = [("GET", path) for path in (
        "/libraries", "/Direct.txt", "/assets/shared.txt", "/assets/merged/root.txt",
        "/assets/merged/library.txt", "/assets/blocked/child.txt", "/assets/a+b.txt",
        "/assets/a%20b.txt", "/assets/literal%2520.txt", *private_paths,
    )]

if options == ["--jsp-descriptor"]:
    cases = [("GET", "/descriptors")] * 2

if options == ["--context-lookup"]:
    cases = [("GET", "/context/first"), ("GET", "/context/second")]

if options == ["--filter-bases"]:
    cases = [("GET", "/filters/run"), ("POST", "/filters/run"),
             ("GET", "/filters/stop"), ("GET", "/filters/invalid")]

if options == ["--unavailable"]:
    cases = [("GET", path) for path in (
        "/info", "/startup", "/lazy", "/lazy", "/permanent", "/permanent",
        "/retry", "/retry", "/temporary", "/temporary", "/info", "/temporary/resume",
        "/retry", "/info",
    )]

reference_options = []
runtime_options = []
if roles_probe:
    reference_options = ["--declare-roles"]
    users = []
    for role in ("reader", "writer", "after", "base", "**", "annotated", "listener"):
        salt = os.urandom(16)
        digest = hashlib.pbkdf2_hmac("sha256", b"fixture", salt, 10000)
        users.append(dict(name="stars" if role == "**" else role, roles=[role],
                          iterations=10000, salt=salt.hex(), hash=digest.hex()))
    realm = root / "realm.json"
    realm.write_text(json.dumps({"users": users}))
    runtime_options = ["--realm", realm]
    cases = [("GET", (path, user["name"])) for path in
             ("/roles/all", "/roles/any", "/roles/static", "/roles/method") for user in users]
    cases.append(("GET", ("/roles/all", None)))

with server(["java", "-Djava.awt.headless=true", "-cp", classpath,
             "ServletReferenceServer", root / "tomcat", root / "app.war", *reference_options]) as port:
    expected = [request(port, *case) for case in cases]
    if roles_probe:
        legacy = options == ["--legacy-roles"]
        wildcard = [200, 200, 403, 200, 200] + ([403, 403] if legacy else [200, 200])
        run_as = b"run as null" if legacy else b"run as report"
        statuses = wildcard + [200] * 7 + [403, 403, 403, 200, 403, 403, 403] + wildcard + [401]
        if ([status for status, body in expected] != statuses
                or b"rejected rejected rejected " not in expected[0][1]
                or run_as not in expected[0][1]
                or b"reader true false false" not in expected[0][1]
                or b"stars false false true" not in expected[4][1]
                or b"closed" not in expected[0][1]):
            raise RuntimeError(f"Tomcat role declaration probe failed: {expected}")
    if options == ["--locales"]:
        if any(item[0] != 200 or b"true\ntrue\n" not in item[6] for item in expected):
            raise RuntimeError(f"Tomcat locale probe failed: {expected}")
        overflows = [index for index, item in enumerate(expected)
                     if item[6].startswith(b"java.lang.IllegalArgumentException:")]
        if overflows != [2, 3, 4, 7]:
            raise RuntimeError(f"Unexpected Tomcat locale limits: {overflows}")
    if options == ["--parameters"]:
        markers = {
            "/params/shared": b"after nested [replacement,",
            "/params/raw-default": b"invalid parameters",
            "/params/raw-latin": "first café au lait".encode(),
            "/params/raw-utf8": "first café au lait".encode(),
            "/params/raw-sjis": "first 日本".encode(),
        }
        for (_, path), result in zip(cases, expected):
            if result[0] != 200 or markers.get(path, b"first ") not in result[6]:
                raise RuntimeError(f"Tomcat parameter probe failed for {path}: {result}")
    if options == ["--unavailable"]:
        if ([item[0] for item in expected] != [200, 404, 503, 404, 404, 404, 503, 404,
                                             503, 404, 200, 200, 200, 200]
                or b"attempt 2" not in expected[-3][6] or b"init 2" not in expected[-2][6]
                or b"starts 1 attempts 2 destroyed 1" not in expected[-1][6]):
            raise RuntimeError(f"Tomcat availability probe failed: {expected}")
    if options == ["--libraries"]:
        if (any(result[0] != 200 for result in expected[:-len(private_paths)])
                or b"loader true true" not in expected[0][6]
                or b"class URL true true true" not in expected[0][6]
                or b"Direct class Direct" not in expected[0][6]
                or b"application class true true true" not in expected[0][6]
                or b"dependency class true true" not in expected[0][6]):
            raise RuntimeError(f"Tomcat library probe did not run successfully: {expected}")
    if options == ["--jsp-descriptor"]:
        markers = [b"shared true", b"urn:example:tags", b"patterns [*.jspx]",
                   b"patterns [/views/*]", b"sizes 1 2"]
        if any(item[0] != 200 or any(m not in item[6] for m in markers) for item in expected):
            raise RuntimeError(f"Tomcat JSP descriptor probe failed: {expected}")
    if options == ["--context-lookup"]:
        for (_, path), result in zip(cases, expected):
            markers = [b"no jsp true", b"server true true", b"/ self", ("shared " + path).encode(),
                       b"push false", b"CoOkIe2 true", b"null header"]
            if result[0] != 200 or any(marker not in result[6] for marker in markers):
                raise RuntimeError(f"Tomcat context lookup failed for {path}: {result}")
    if options == ["--filter-bases"]:
        if ([item[0] for item in expected] != [200, 200, 202, 200]
                or b"outer/mode/active/1" not in expected[0][6]
                or b"endpoint" not in expected[1][6] or b"endpoint" in expected[2][6]
                or b"config reads=3" not in expected[0][6]
                or b"null request=true" not in expected[3][6]
                or b"null not HttpServletResponse" not in expected[3][6]):
            raise RuntimeError(f"Tomcat filter probe failed: {expected}")
failed = False
for artifact in ("app.wasm", "app.component.wasm"):
    mismatches = 0
    with server([cli, "serve", "--addr", "127.0.0.1:0", *runtime_options, root / artifact]) as port:
        for case, reference in zip(cases, expected):
            actual = request(port, *case)
            if reference != actual:
                print(artifact, case, "Tomcat", reference, "javawc", actual, sep="\n")
                mismatches += 1
    if mismatches:
        failed = True
    else:
        print(f"PASS {artifact} ({len(cases)} requests)")
sys.exit(int(failed))
