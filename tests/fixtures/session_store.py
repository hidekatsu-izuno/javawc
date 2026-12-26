import http.client
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import time

cli, directory, backend = sys.argv[1:]
work = Path(directory)


def request(module, path, expected, cookie=None, *, access=None, status=200):
    # Start a fresh process for each request to exclude in-memory hits.
    with tempfile.TemporaryFile() as log:
        args = (["--session-store", "nosql:" + module, str(work / "app.war")]
                if module in ("other", "direct") else [str(work / (module + ".wasm"))])
        server = subprocess.Popen([cli, "run", "--listen", "127.0.0.1:0",
                                   *(permissions if access is None else access), *args],
                                  stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(600):
                match = re.search(rb"Serving HTTP on http://127.0.0.1:(\d+)/",
                                  os.pread(log.fileno(), 65536, 0))
                if match:
                    break
                if server.poll() is not None:
                    raise RuntimeError("startup failed")
                time.sleep(.1)
            else:
                raise TimeoutError()
            conn = http.client.HTTPConnection("127.0.0.1", int(match[1]), timeout=30)
            conn.request("GET", path, headers={"Cookie": cookie} if cookie else {})
            response = conn.getresponse()
            body = response.read().decode().strip()
            assert response.status == status, (module, path, response.status, body)
            if expected is not None:
                assert body == expected, (module, path, body)
            conn.close()
            return response.getheader("Set-Cookie", "").split(";")[0]
        except Exception:
            print(os.pread(log.fileno(), 65536, 0).decode(errors="replace"), file=sys.stderr)
            raise
        finally:
            server.terminate()
            server.wait(timeout=15)


def redis(*args):
    return subprocess.check_output(["redis-cli", "-h", "127.0.0.1", "-p", str(port),
                                    "--raw", *args], text=True, timeout=5).strip()


def check(namespace=None, cookie=None):
    expected = [] if not cookie else [namespace + ":" + cookie.split("=", 1)[1]]
    if backend == "redis":
        keys = redis("KEYS", "*").splitlines()
        if expected:
            assert int(redis("TTL", expected[0])) > 0
    else:
        keys = [p.name for p in (work / "data").iterdir()]
    assert keys == expected, "unexpected session keys"


def redis_access(number):
    return ["--allow-dir", "", "--allow-net", f"127.0.0.1:{number}", f"-Dprobe.redis.port={number}"]


def denied(command, path, cookie=None):
    # Only change permissions on our disposable child process.
    assert store.poll() is None
    assert f"process_id:{store.pid}" in redis("INFO", "server").splitlines()
    assert redis("ACL", "SETUSER", "default", "-" + command) == "OK"
    try:
        assert not request("shop", path, None, cookie, status=500)
    finally:
        assert redis("ACL", "SETUSER", "default", "+" + command) == "OK"


def failures(cookie):
    key = "shop:" + cookie.split("=", 1)[1]
    # A locally reserved, non-listening port guarantees connection refusal.
    with socket.socket() as unavailable:
        unavailable.bind(("127.0.0.1", 0))
        access = redis_access(unavailable.getsockname()[1])
        assert not request("shop", "/", None, cookie, access=access, status=500)
    check("shop", cookie)
    request("shop", "/", "false/42/x:y/true", cookie)

    # A rejected timeout update must not shorten the persisted session.
    denied("set", "/short", cookie)
    assert int(redis("TTL", key)) > 1
    request("shop", "/", "false/42/x:y/true", cookie)

    cli_args = ["redis-cli", "-h", "127.0.0.1", "-p", str(port)]
    def record():
        return subprocess.check_output([*cli_args, "--raw", "GET", key])[:-1]

    for path in ("/rotate", "/delete"):
        before = record()
        denied("del", path, cookie)
        check("shop", cookie)
        assert record() == before, "failed deletion rewrote the stored session"
        request("shop", "/", "false/42/x:y/true", cookie)

    # Retain the first field, damage the last one in an otherwise valid entity.
    # DataOutputStream ends the record with three longs and one int.
    raw = record()
    start = 2 + len(key) + 2
    stop = len(raw) - 28
    assert raw[start:start + 2] == b"1;" and stop > start + 8
    bad = raw[:stop - 4] + b"999:" + raw[stop:]
    subprocess.run([*cli_args, "-x", "SET", key], input=bad, check=True, stdout=subprocess.PIPE)
    request("shop", "/", "missing", cookie)
    check()


def exercise():
    new = "true/42/x:y/false"
    saved = "false/42/x:y/true"
    cookie = request("plain", "/set", new)
    assert cookie.startswith("JSESSIONID=")
    check()
    request("plain", "/", "missing", cookie)
    cookie = request("shop", "/set", new)
    assert cookie.startswith("JSESSIONID=")
    check("shop", cookie)
    request("plain", "/", "missing", cookie)
    request("other", "/", "missing", cookie)
    check("shop", cookie)
    rotated = request("shop", "/rotate", saved, cookie)
    assert rotated.startswith("JSESSIONID=") and rotated != cookie
    check("shop", rotated)
    request("shop", "/", "missing", cookie)
    request("shop", "/", saved, rotated)
    request("shop", "/delete", "deleted", rotated)
    check()
    scalars = request("shop", "/scalars", "scalars")
    check("shop", scalars)
    request("shop", "/check-scalars", "scalars", scalars)
    request("shop", "/delete", "deleted", scalars)
    check()
    if backend == "redis":
        denied("set", "/set")
        check()
        failures(request("shop", "/set", new))
    cookie = request("direct", "/set", new)
    check("direct", cookie)
    request("direct", "/short", saved, cookie)
    time.sleep(1.1)
    if backend == "redis":
        check()  # Provider TTL must expire even before the next HTTP request.
    request("direct", "/", "missing", cookie)
    check()
    print("PASS", backend, "opt-in sessions, namespaces, restoration, rotation, invalidation and expiry")


if backend == "file":
    permissions = ["--allow-dir", str(work / "data") + "::/data", "--allow-net", ""]
    exercise()
else:
    with socket.socket() as address:
        address.bind(("127.0.0.1", 0))
        port = address.getsockname()[1]
    permissions = redis_access(port)
    store = subprocess.Popen(["redis-server", "--bind", "127.0.0.1", "--port", str(port),
                              "--dir", str(work), "--save", "", "--appendonly", "no",
                              "--loglevel", "warning"])
    try:
        for _ in range(100):
            if store.poll() is not None:
                raise RuntimeError("Redis exited before startup")
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=1):
                    break
            except OSError:
                time.sleep(.05)
        else:
            raise TimeoutError("Redis startup")
        assert f"process_id:{store.pid}" in redis("INFO", "server").splitlines()
        exercise()
    finally:
        store.terminate()
        store.wait(timeout=10)
