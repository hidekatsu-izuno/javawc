"""Check a small SocketHandler payload on a private loopback listener."""
import socket
import subprocess
import sys

with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    listener.settimeout(5)
    subprocess.run([*sys.argv[1:], str(listener.getsockname()[1])], check=True, timeout=90)
    with listener.accept()[0] as connection:
        connection.settimeout(5)
        with connection.makefile("rb") as stream:
            data = stream.read()
    if data != "socket 東京\nsecond\n".encode():
        raise SystemExit(f"unexpected log payload {data!r}")
