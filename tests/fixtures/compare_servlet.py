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
def server(command, env=None):
    with tempfile.TemporaryFile() as log:
        process = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, env=env)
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
            if dynamic_availability and sys.exc_info()[0] is None:
                log.seek(0)
                events = re.findall(rb"unavailable-((?:supplied-)?(?:destroy|release))", log.read())
                if events != [b"destroy", b"release", b"supplied-destroy"]:
                    raise RuntimeError(f"Unexpected permanent servlet cleanup: {events}")
            if servlet_probe and sys.exc_info()[0] is None:
                log.seek(0)
                output = log.read()
                for action in (b"destroy", b"release"):
                    names = re.findall(rb"servlet-" + action + rb" (\w+)", output)
                    if sorted(names) != [b"eager", b"lazy", b"supplied"]:
                        raise RuntimeError(f"Servlet shutdown failed: {output[-1500:]}")
            if filter_probe and sys.exc_info()[0] is None:
                log.seek(0)
                output = log.read()
                for action in (b"destroy", b"release"):
                    names = re.findall(rb"filter-" + action + rb" (\w+):", output)
                    if sorted(names) != [b"declared", b"instance", b"named", b"type"]:
                        raise RuntimeError(f"Filter shutdown failed: {output[-1500:]}")
            if listener_probe and sys.exc_info()[0] is None:
                log.seek(0)
                output = log.read()
                stopped = re.findall(rb"listener-stop (\w+)", output)
                if stopped != [b"context", b"named"]:
                    raise RuntimeError(f"Listener shutdown failed: {output[-1500:]}")


def request(port, method, path):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        if path == "/temporary/resume":
            time.sleep(1.1)
            path = "/temporary"
        if pages_probe:
            connection.request(method, path, headers={"X-Test": "example"}, body=b"")
        elif roles_probe or security_probe:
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
        elif upload_probe and method == "POST":
            body = (b'--upload-boundary\r\nContent-Disposition: form-data; name="upload"; filename="data.bin"\r\n'
                    b'Content-Type: application/octet-stream\r\n\r\n\x00\x7f\xff\r\n--upload-boundary--\r\n')
            connection.request(method, path, body=body,
                               headers={"Content-Type": "multipart/form-data; boundary=upload-boundary"})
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
        if pages_probe:
            return (reply.status, reply.getheader("Content-Type"), body, reply.getheader("Allow"))
        if security_probe and reply.status == 302:
            return (reply.status, reply.getheader("Location"))
        if roles_probe or lifecycle_probe or security_probe or listener_probe or filter_probe or servlet_probe:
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
        if retry and availability_probe:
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
pages_probe = options in (["--jsp-pages"], ["--jsp-only"])
jsp_file_probe = options in (["--dynamic-jsp-file"], ["--legacy-jsp-file"])
dynamic_availability = options in (["--dynamic-unavailable"], ["--legacy-unavailable"])
availability_probe = dynamic_availability or options == ["--unavailable"]
servlet_probe = options in (["--dynamic-servlets"], ["--legacy-servlets"], ["--startup-servlets"])
filter_probe = options in (["--dynamic-filters"], ["--legacy-filters"])
listener_probe = options in (["--dynamic-listeners"], ["--legacy-listeners"])
security_probe = options in (["--dynamic-security"], ["--legacy-security"])
roles_probe = options in (["--declare-roles"], ["--legacy-roles"])
lifecycle_probe = options in (["--lifecycle"], ["--lifecycle-complete"], ["--lifecycle-xml"])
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

distributed = options in (["--distributable"], ["--shared-fragment"],
                          ["--excluded-fragment"], ["--complete-fragment"])
session_probe = distributed or options in (["--local-fragment"], ["--local-session"])
if session_probe:
    cases = [("GET", "/session")] * 2

if pages_probe:
    private_paths = ("/WEB-INF/view.jsp",)
    cases = [("GET", "/hello.jsp" + query) for query in
             ("", "?name=", "?name=A&name=B", "?name=%E6%97%A5%F0%9F%92%BB")]
    cases += [("POST", "/hello.jsp?name=posted"), ("HEAD", "/hello.jsp"),
              ("GET", "/named?name=alias"), ("GET", "/report.jspx?name=xml"),
              ("GET", "/WEB-INF/view.jsp"), ("GET", "/include.jsp?name=include"),
              ("GET", "/send.jsp?view=/hello.jsp&name=forward"),
              ("GET", "/send.jsp?view=/WEB-INF/view.jsp&name=internal"),
              ("GET", "/welcome/?name=welcome"), ("GET", "/name.page?name=custom"),
              ("GET", "/library.jsp?name=jar"), ("OPTIONS", "/hello.jsp")]
    if options == ["--jsp-pages"]:
        cases += [("GET", "/go?name=forward"), ("GET", "/embed?name=include")]

if jsp_file_probe:
    cases = [("GET", path) for path in ("/page", "/second", "/original")]

if options == ["--jsp-descriptor"]:
    cases = [("GET", "/descriptors")] * 2

if options == ["--context-lookup"]:
    cases = [("GET", "/context/first"), ("GET", "/context/second")]

if options == ["--filter-bases"]:
    cases = [("GET", "/filters/run"), ("POST", "/filters/run"),
             ("GET", "/filters/stop"), ("GET", "/filters/invalid")]

upload_probe = options in (["--uploads"], ["--legacy-uploads"])
if upload_probe:
    cases = [(method, path) for path in ("/disk", "/memory", "/relative", "/absolute", "/external", "/retry")
             for method in ("POST", "GET")]
    cases.extend([("POST", "/delete"), ("POST", "/missing")])
tempdir_probe = options in (["--tempdir"], ["--legacy-tempdir"])
if tempdir_probe:
    cases = [("GET", "/write"), ("GET", "/read")]
if options in (["--ordered"], ["--legacy-ordered"]):
    cases = [("GET", "/ordered")]
if options == ["--legacy-api"]:
    cases = [("GET", "/legacy")]
if options == ["--servlet-api"]:
    cases = [("GET", "/api")]
if availability_probe:
    cases = [("GET", path) for path in (
        "/info", "/startup", "/lazy", "/lazy", "/permanent", "/permanent",
        "/retry", "/retry", "/temporary", "/temporary", "/info", "/temporary/resume",
        "/retry", "/info",
    )]

if dynamic_availability:
    cases.insert(9, ("GET", "/other"))
    cases[6:6] = [("GET", "/supplied")] * 2
reference_options = ["--listeners"] if dynamic_availability else []
runtime_options = ["--dir", root / "external"] if upload_probe else []
if lifecycle_probe:
    reference_options = ["--lifecycle"]
    cases = [("GET", path) for path in ("/report", "/work", "/report", "/work", "/report")]
if roles_probe or security_probe:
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

if security_probe:
    runtime_options += ["--https-redirect-origin", "https://127.0.0.1"]
    cases = [(method, (path, user)) for path in ("/rules", "/alias")
             for method, user in (("GET", None), ("POST", None), ("POST", "reader"),
                                  ("POST", "writer"), ("PUT", None), ("DELETE", None),
                                  ("PATCH", None), ("PATCH", "reader"), ("PATCH", "stars"))]
    cases.extend([("GET", ("/fixed", None)), ("GET", ("/locked", None))])

if listener_probe:
    reference_options = ["--listeners"]
    cases = [("GET", "/events")] * 2

if filter_probe:
    reference_options = ["--listeners"]
    cases = [("GET", "/filtered/one"), ("GET", "/filtered/two"), ("GET", "/other")]

if servlet_probe:
    reference_options = ["--listeners"]
    cases = [("GET", path) for path in ("/fixed", "/eager/test", "/supplied", "/lazy",
                                        "/fixed", "/sample.txt")]
    cases.append(("POST", "/eager/test"))

with server(["java", "-Djava.awt.headless=true", "-cp", classpath,
             "ServletReferenceServer", root / "tomcat", root / "app.war", *reference_options]) as port:
    expected = [request(port, *case) for case in cases]
    if pages_probe:
        if any(item[0] != (404 if path in private_paths else 200)
               for (_, path), item in zip(cases, expected)) or expected[2][2] != "こんにちは\nname=A / example\n".encode():
            raise RuntimeError(f"Tomcat JSP rendering failed: {[(x[0], x[2][:200] if len(x)>1 else None) for x in expected]}")
    if jsp_file_probe:
        pages = (b"page /WEB-INF/page.jsp inherited local", b"second /another.jsp inherited null",
                 b"jsp /original.jsp inherited null")
        for result, page in zip(expected, pages):
            if result[0] != 200 or result[6].splitlines() != [
                    b"relative missing ServletJspFileProbe true false true", page, b"closed"]:
                raise RuntimeError(f"Tomcat JSP registration failed: {expected}")
    if servlet_probe:
        if ([status for status, _ in expected] != [200] * 6 + [403]
                or b"filtered eager:new+:two:1" not in expected[1][1]
                or b"eager fixed supplied true true true true true rejected closed" not in expected[0][1]
                or b"lazy:new+:three:1" not in expected[0][1]
                or b"supplied:kept:one:1" not in expected[2][1]
                or b"lazy:new+:three:2" not in expected[3][1]
                or expected[5][1] != b"asset\n"):
            raise RuntimeError(f"Tomcat servlet registration failed: {expected}")
    if filter_probe:
        if (any(status != 200 for status, _ in expected)
                or b"instance:first:kept+:1 declared:xml:new+:1 type:middle:new+:1 named:last:new+:1" not in expected[0][1]
                or b"true true 4 rejected closed" not in expected[0][1]
                or b"instance:" in expected[2][1]):
            raise RuntimeError(f"Tomcat filter registration failed: {expected}")
    if listener_probe:
        if (any(status != 200 for status, _ in expected)
                or b"ready constructor invalid missing" not in expected[0][1]
                or b"+instance1 +class1 +named1 +late1" not in expected[0][1]
                or b"-late -named -class -instance" not in expected[1][1]
                or b"create session-attr rotate destroy closed" not in expected[0][1]):
            raise RuntimeError(f"Tomcat listener probe failed: {expected}")
    if security_probe:
        if ([status for status, _ in expected] != [200, 401, 403, 200, 302, 403, 401, 200, 200] * 2 + [403, 403]
                or expected[0][1] != b"true 1 true closed GET\n"):
            raise RuntimeError(f"Tomcat dynamic security probe failed: {expected}")
    if upload_probe:
        for (method, path), result in zip(cases, expected):
            if path == "/missing":
                markers = [b"unavailable"]
            elif path == "/delete":
                markers = [b"deleted=-2:127:0"]
            elif method == "GET":
                markers = [b"bytes=0:127:255:-1\ndeleted=true"]
            else:
                markers = [b"size=3 name=data.bin", b"saved=true", b"retained=127:0", b"second=127:255"]
                if path == "/retry":
                    markers.append(b"retry=0")
            if result[0] != 200 or any(marker not in result[6] for marker in markers):
                raise RuntimeError(f"Tomcat upload probe failed for {path}: {result}")
    if tempdir_probe:
        for result, marker in zip(expected, (b"new=true", b"read=123:-1\ndeleted=true\nleft=true")):
            if (result[0] != 200 or marker not in result[6]
                    or b"directory=true:true:true:true:true" not in result[6]
                    or b"binding=true:true:true" not in result[6]):
                raise RuntimeError(f"Tomcat temporary directory probe failed: {expected}")
    if options in (["--ordered"], ["--legacy-ordered"]):
        markers = (b"libraries=[Beta.jar, Alpha.jar]", b"enumerated=true", b"identity=true:true",
                   b"scis=true:true:null", b"params=present:present:null", b"live-list=true",
                   b"replaced=true", b"removed=true:true")
        if expected[0][0] != 200 or any(marker not in expected[0][6] for marker in markers):
            raise RuntimeError(f"Tomcat ordered libraries probe failed: {expected}")
    if options == ["--legacy-api"] and (expected[0][0] != 202 or b"present 1" not in expected[0][6]):
        raise RuntimeError(f"Tomcat legacy API probe failed: {expected}")
    if options == ["--servlet-api"] and (expected[0][0] != 200 or b"1 2 2 3 4 5 6" not in expected[0][6]):
        raise RuntimeError(f"Tomcat Servlet API probe failed: {expected}")
    if lifecycle_probe:
        start, end = (b"context gate", b"new init service destroy") if options == ["--lifecycle-complete"] else (
            b"listener context filter gate", b"new base worker init service destroy base-end worker-end")
        if options == ["--lifecycle-xml"]:
            end = b"new base xml init service destroy base-end xml-end"
        done = start + b" " + end + b"\n"
        if expected != [(200, start + b"\n"), (404, None), (200, done), (404, None), (200, done)]:
            raise RuntimeError(f"Tomcat lifecycle probe failed: {expected}")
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
    if availability_probe:
        statuses = [200, 404, 503, 404, 404, 404, 503, 404, 503, 404, 200, 200, 200, 200]
        if dynamic_availability:
            statuses.insert(9, 200)
            statuses[6:6] = [404, 404]
            if b"independent" not in expected[11][6]:
                raise RuntimeError("Second registration incorrectly suspended")
        if ([item[0] for item in expected] != statuses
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
    if session_probe:
        markers = [b"other true 42 hello", b"local true true true", b"name parameter cannot be null"]
        if distributed:
            markers.extend([b"Non-serializable attribute [item]", b"before true 1 0 0", b"after true 1 0"])
        else:
            markers.extend([b"accepted", b"before false 1 1 1", b"after true 1 1"])
        if any(item[0] != 200 or any(m not in item[6] for m in markers) for item in expected):
            raise RuntimeError(f"Tomcat session probe failed: {expected}")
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
    env = None
    if tempdir_probe:
        temporary = root / (artifact + ".tmp")
        temporary.mkdir()
        env = dict(os.environ, TMPDIR=str(temporary))
    with server([cli, "serve", "--addr", "127.0.0.1:0", *runtime_options, root / artifact], env=env) as port:
        for case, reference in zip(cases, expected):
            actual = request(port, *case)
            if reference != actual:
                print(artifact, case, "Tomcat", reference, "javawc", actual, sep="\n")
                mismatches += 1
        if tempdir_probe:
            live = list(temporary.glob("javawc-upload-*"))
            if len(live) != 1 or not (live[0] / "cleanup.bin").is_file():
                raise RuntimeError(f"Missing deployment file in {temporary}")
            if os.name == "posix" and live[0].stat().st_mode & 0o077:
                raise RuntimeError(f"Deployment directory permissions are too broad: {live[0]}")
    if tempdir_probe and list(temporary.glob("javawc-upload-*")):
        raise RuntimeError(f"Servlet temporary directory survived shutdown: {temporary}")
    if mismatches:
        failed = True
    else:
        print(f"PASS {artifact} ({len(cases)} requests)")
sys.exit(int(failed))
