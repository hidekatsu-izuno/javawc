"""Reserve a loopback port without listening so the OS refuses connections."""
import socket
import subprocess
import sys

with socket.socket() as port:
    port.bind(("127.0.0.1", 0))
    subprocess.run([*sys.argv[1:], str(port.getsockname()[1])], check=True, timeout=30)
