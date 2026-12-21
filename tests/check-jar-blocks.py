"""Check physical blocks behind ServletContext, JarFile and classpath reads."""
import gzip
import random
from pathlib import Path
import struct
import sys
import zlib


def varint(stream):
    value = 0
    for shift in range(0, 35, 7):
        byte = stream.read(1)[0]
        value |= (byte & 127) << shift
        if byte < 128:
            return value
    raise ValueError("invalid Wasm length")


def records(stream):
    assert stream.read(8) == b"\0asm\1\0\0\0"
    while kind := stream.read(1):
        length = varint(stream)
        end = stream.tell() + length
        if kind == b"\0" and stream.read(varint(stream)) == b"javawc.resources.lz4.v1":
            count, = struct.unpack("<I", stream.read(4))
            for _ in range(count):
                tag, size, plan, stored, crc = struct.unpack("<BIIII", stream.read(17))
                yield tag, size, crc, stream.read(stored)
        stream.seek(end)


root = Path(sys.argv[1])
text = (b"virtual JAR: classpath and servlet payload\n" * 2048)
# A valid gzip member with plenty of repetition. A plain entropy heuristic
# would compress it again.
media = gzip.compress(text, compresslevel=0, mtime=0)
# Zstd frame with one raw block, and a bzip2 signature spanning two
# resource blocks. Use neutral filenames to exercise byte detection.
zstd = (b"\x28\xb5\x2f\xfd\xa0" + struct.pack("<I", len(text))
        + ((len(text) << 3) | 1).to_bytes(3, "little") + text)
bzip = b"BZh9" + b"B" * 300000
block = 256 * 1024
weak = random.Random(125).randbytes(97500) + bytes(2500)
files = {"payload.txt": text, "payload.gz": media, "frame.bin": zstd,
         "signature.bin": bzip, "unknown.bin": weak, "plain.bz2": text + b"!"}
if len(sys.argv) == 2:
    for name, content in files.items():
        (root / name).write_bytes(content)
else:
    with open(sys.argv[2], "rb") as stream:
        blocks = list(records(stream))
    assert any(tag & 127 == 6 for tag, *_ in blocks), "missing virtual JAR headers"
    assert any(tag & 127 == 1 for tag, *_ in blocks), "missing virtual class records"
    for name, expected, kind in [
            ("payload.txt", text, 128), ("payload.gz", media, 0), ("frame.bin", zstd, 0),
            ("bzip2 first", bzip[:block], 0), ("bzip2 tail", bzip[block:], 0),
            ("unknown.bin", weak, 0), ("plain.bz2", files["plain.bz2"], 128)]:
        hits = [(tag, data) for tag, size, crc, data in blocks
                if size == len(expected) and crc == zlib.crc32(expected)]
        assert len(hits) == 1, (name, len(hits))
        tag, data = hits[0]
        assert tag == kind, (name, tag)
        assert (data == expected if kind == 0 else len(data) * 20 <= len(expected) * 19)
    print("PASS shared JAR blocks, LZ4 threshold, gzip, Zstd and bzip2 signatures")
