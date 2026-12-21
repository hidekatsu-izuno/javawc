"""Observe scratch files in the isolated ZipSpoolProbe directory on Linux."""
import ctypes
import os
import struct
import subprocess
import sys

CREATE = 0x100
DELETE = 0x200
MOVED_FROM = 0x40
libc = ctypes.CDLL(None, use_errno=True)
directory = os.fsencode(sys.argv[1])
fd = libc.inotify_init1(os.O_NONBLOCK | os.O_CLOEXEC)
if fd < 0 or libc.inotify_add_watch(fd, directory, CREATE | DELETE | MOVED_FROM) < 0:
    raise OSError(ctypes.get_errno(), "cannot monitor ZipSpoolProbe directory")
try:
    subprocess.run(sys.argv[2:], check=True)
    active = set()
    removed = 0
    counts = []
    while True:
        try:
            data = os.read(fd, 65536)
        except BlockingIOError:
            break
        offset = 0
        while offset < len(data):
            _, mask, _, length = struct.unpack_from("iIII", data, offset)
            offset += 16
            name = data[offset:offset + length].rstrip(b"\0")
            offset += length
            if not name.startswith(b".javawc-") or not name.endswith(b".tmp"):
                continue
            if mask & CREATE:
                active.add(name)
            elif mask & DELETE:
                active.remove(name)
                removed += 1
            elif mask & MOVED_FROM:
                active.remove(name)
                counts.append(removed)
                removed = 0
    # Each archive is committed by rename. The small default entry should
    # stay in memory. Both forced and large entries spill the stream and
    # append channel, plus their compressed copies. At exactly 10 MiB,
    # only the append channel and its compressed copy need scratch files.
    if active or removed or counts != [0, 4, 2, 4]:
        raise AssertionError((active, removed, counts))
finally:
    os.close(fd)
