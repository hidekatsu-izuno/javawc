"""Observe the guest's configuration reads independently of its return values."""
import ctypes
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time

cli, wasm, version = sys.argv[1:]
configs = {
    "logging": "test.loaded=yes",
    "net": "http.proxyHost=proxy.invalid",
    "jaxp": "javax.xml.accessExternalStylesheet=file",
}
libc = ctypes.CDLL(None, use_errno=True)
OPEN, CLOSE_READ, OVERFLOW, DIRECTORY = 0x20, 0x10, 0x4000, 0x40000000


def opened(fd):
    names = []
    while True:
        try:
            data = os.read(fd, 65536)
        except BlockingIOError:
            return names
        pos = 0
        while pos < len(data):
            _, mask, _, length = struct.unpack_from("iIII", data, pos)
            pos += 16
            if mask & OVERFLOW:
                raise RuntimeError("inotify queue overflow")
            # The descriptor-relative lookup also opens the watched directory.
            if mask & OPEN and not mask & DIRECTORY:
                names.append(os.fsdecode(data[pos:pos + length].rstrip(b"\0")))
            pos += length


with tempfile.TemporaryDirectory() as tmp:
    base = Path(tmp)
    home = base / "home"
    home.mkdir(mode=0o555)
    profile = base / "profile"
    conf = profile / "javawc" / ("lib" if version == "8" else "conf")
    conf.mkdir(parents=True)
    for name, value in configs.items():
        (conf / (name + ".properties")).write_text(value + "\n", encoding="ascii")
    conf.chmod(0o555)
    fd = libc.inotify_init1(os.O_NONBLOCK | os.O_CLOEXEC)
    try:
        if fd < 0 or libc.inotify_add_watch(fd, os.fsencode(conf), OPEN | CLOSE_READ) < 0:
            raise OSError(ctypes.get_errno(), "inotify")
        for user in (False, True):
            # No Java executable on PATH, JAVA_HOME, inherited application settings or mounts.
            env = {"PATH": "", "HOME": str(home)}
            if user:
                env["XDG_CONFIG_HOME"] = str(profile)
            for api in ("none", *configs):
                start = time.monotonic_ns()
                result = subprocess.check_output(
                    [cli, "run", "--allow-dir", "", "--allow-net", "", wasm, "--", api],
                    env=env, text=True)
                elapsed = time.monotonic_ns() - start
                reads = opened(fd)
                flag, first, repeat = map(int, result.split())
                expected = user and api != "none"
                files = [api + ".properties"] if expected else []
                if reads != files or flag != int(expected):
                    raise AssertionError((version, user, api, reads, files, result))
                print(f"Java {version} user={user} {api}: opens={len(reads)} "
                      f"process_ms={elapsed/1e6:.3f} first_ns={first} repeat_ns={repeat}", flush=True)
        if (home / ".config/javawc").exists():
            raise AssertionError("unexpected configuration directory")
    finally:
        if fd >= 0:
            os.close(fd)
        conf.chmod(0o755)
        home.chmod(0o755)
