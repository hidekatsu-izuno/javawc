"""Loopback WebSocket peer for the Java and Wasm frame comparison."""
import base64
import hashlib
import socket
import ssl
import subprocess
import sys


def receive(stream):
    first, length = stream.read(2)
    if not length & 128:
        raise AssertionError("unmasked client frame")
    length &= 127
    if length == 126:
        length = int.from_bytes(stream.read(2), "big")
    elif length == 127:
        length = int.from_bytes(stream.read(8), "big")
    if length > 256:
        raise AssertionError("unexpected client frame length")
    key = stream.read(4)
    data = stream.read(length)
    return first, bytes(b ^ key[i % 4] for i, b in enumerate(data))


def expect(actual, expected):
    if actual != expected:
        raise AssertionError((actual, expected))


def exchange(sock, path, strict=False):
    sock.settimeout(10)
    with sock.makefile("rb") as stream:
        expect(stream.readline().split()[1], path)
        headers = {}
        while True:
            line = stream.readline()
            if line == b"\r\n":
                break
            name, value = line.split(b":", 1)
            headers[name.lower()] = value.strip()
        key = headers[b"sec-websocket-key"] + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        accept = base64.b64encode(hashlib.sha1(key).digest())
        sock.sendall(b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\n"
                     b"Upgrade: websocket\r\nSec-WebSocket-Protocol: probe\r\n"
                     b"Sec-WebSocket-Accept: " + accept + b"\r\n\r\n")
        if path == b"/client":
            expect(receive(stream), (0x88, b"\x03\xe8bye"))
            sock.sendall(b"\x88\x05\x03\xe8bye")
            return
        if path in (b"/invalid", b"/utf8"):
            # Either a continuation without a message or a truncated UTF-8 sequence.
            if path == b"/invalid":
                sock.sendall(b"\x80\x00")
                expected = 1002
            else:
                sock.sendall(b"\x01\x02a\xe3\x80\x01\x81")
                expected = 1007
            # OpenJDK can close the transport before its asynchronous
            # protocol reply reaches us. Require the reply on javawc TLS.
            if not isinstance(sock, ssl.SSLSocket):
                expect(stream.read(1), b"")
            elif strict or stream.peek(1):
                expect(receive(stream), (0x88, expected.to_bytes(2, "big")))
            return
        if path == b"/frames":
            expect(receive(stream), (1, b"abc"))
            expect(receive(stream), (128, "日本".encode()))
            expect(receive(stream), (2, bytes([10, 11])))
            expect(receive(stream), (128, bytes([13])))
            expect(receive(stream), (0x82, bytes(range(256))))
            expect(receive(stream), (0x89, b"*"))
            # Split one UTF-8 code point across a ping and two data frames.
            sock.sendall(b"\x8a\x01*\x01\x02a\xe3\x89\x01!\x80\x03\x81\x82b"
                         b"\x02\x02\x00\xff\x80\x01\x07")
            expect(receive(stream), (0x8a, b"!"))
            sock.sendall(b"\x88\x00")
            expected = b"\x03\xe8"
        else:
            sock.sendall(b"\x88\x06\x0b\xb9done")
            expected = b"\x0b\xb9"
        reply = receive(stream)
        expect(reply, (0x88, expected))


def serve(server, context, mode):
    if mode == "--untrusted":
        conn, _ = server.accept()
        with conn:
            conn.settimeout(10)
            try:
                with context.wrap_socket(conn, server_side=True):
                    raise AssertionError("untrusted certificate accepted")
            except ssl.SSLError:
                return
    for endpoint in [b"/frames", b"/failed", b"/invalid", b"/utf8", b"/client"]:
        conn, _ = server.accept()
        with conn:
            conn.settimeout(10)
            if context:
                with context.wrap_socket(conn, server_side=True) as secure:
                    exchange(secure, endpoint, mode == "--tls-strict")
            else:
                exchange(conn, endpoint)


if __name__ == "__main__":
    command = sys.argv[1:]
    context = None
    mode = command[0]
    if mode in ("--tls", "--tls-strict", "--untrusted"):
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(command[1], command[2])
        command = command[3:]
    with socket.socket() as server:
        server.bind(("127.0.0.1", 0))
        server.listen()
        server.settimeout(12)
        command.append(str(server.getsockname()[1]))
        if context:
            command.append(mode)
        with subprocess.Popen(command) as client:
            try:
                serve(server, context, mode)
                sys.exit(client.wait(timeout=10))
            finally:
                if client.poll() is None:
                    client.kill()
