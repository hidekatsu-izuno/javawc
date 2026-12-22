"""Usage: tools/low-load python3 tools/runtime-properties.py [--write|--check] JAVA8 JAVA11 JAVA17 JAVA21 JAVA25

With no option only measure the candidate formats. Publish only after all
input JDKs have reloaded and compared every effective property.
"""
import ctypes
import ctypes.util
from pathlib import Path
import subprocess
import sys
import tempfile

mode = sys.argv.pop(1) if sys.argv[1:2] in (["--check"], ["--write"]) else None
destination = Path(__file__).resolve().parents[1] / "src/runtime_data/configuration"
bundles = {}

if len(sys.argv) != 6:
    sys.exit(__doc__)

lz4 = ctypes.CDLL(ctypes.util.find_library("lz4") or "liblz4.so.1")
lz4.LZ4_compress_HC.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int,
                                ctypes.c_int, ctypes.c_int]
lz4.LZ4_decompress_safe.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_int]


def compress(data):
    buf = ctypes.create_string_buffer(lz4.LZ4_compressBound(len(data)))
    size = lz4.LZ4_compress_HC(data, buf, len(data), len(buf), 9)
    if size <= 0:
        raise RuntimeError("LZ4 HC9 compression failed")
    restored = ctypes.create_string_buffer(len(data))
    if (lz4.LZ4_decompress_safe(buf, restored, size, len(data)) != len(data)
            or restored.raw != data):
        raise RuntimeError("LZ4 round trip failed")
    return buf.raw[:size]


def measure(files):
    # The file presence mask distinguishes absent from present but empty.
    presence = sum(1 << i for i, path in enumerate(files) if path.exists())
    raw = [p.with_name(p.name + ".raw").read_bytes() for p in files if p.exists()]
    unique = {}
    for i, path in enumerate(files):
        if path.exists():
            data = path.read_bytes()
            unique[data] = unique.get(data, 0) | (1 << i)
    whole = b"".join(bytes([mask]) + len(data).to_bytes(4, "little") + data
                     for data, mask in unique.items())
    values = {}
    for i, path in enumerate(files):
        if path.exists():
            for line in path.read_bytes().splitlines(keepends=True):
                values[line] = values.get(line, 0) | (1 << i)
    packed = bytes([presence]) + b"".join(bytes([mask]) + line for line, mask in sorted(values.items()))
    name = files[0].name
    if name != "java.security" and mode:
        # The presence mask stays outside the compressed block. A missing
        # file (notably jaxp.properties before 21) costs no decompression.
        data = packed[1:]
        if mode == "--write":
            bundles[name] = packed[:1] + len(data).to_bytes(2, "little") + compress(data)
        else:
            block = (destination / (name + ".lz4")).read_bytes()
            size = int.from_bytes(block[1:3], "little")
            decoded = ctypes.create_string_buffer(size)
            if (len(block) < 3 or block[0] != presence or
                    lz4.LZ4_decompress_safe(block[3:], decoded, len(block) - 3, size) != size
                    or decoded.raw != data):
                raise ValueError(f"Bundled settings differ for {name}")
    # Mask bytes can be LF or CR. Consume the mask before looking for a newline.
    for i, path in enumerate(files):
        if packed[0] & (1 << i):
            offset = 1
            restored = bytearray()
            while offset < len(packed):
                end = packed.index(b"\n", offset + 1) + 1
                if packed[offset] & (1 << i):
                    restored += packed[offset + 1:end]
                offset = end
            if restored != path.read_bytes():
                raise ValueError(f"Changed data in {path}")
            path.write_bytes(restored)
    return (sum(map(len, raw)), sum(len(compress(data)) for data in raw),
            sum(p.stat().st_size for p in files if p.exists()), len(compress(whole)),
            len(packed), len(compress(packed)))


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", "-d", tmp,
                    Path(__file__).with_name("RuntimeProperties.java")], check=True)
    runs = []
    for version, java in zip((8, 11, 17, 21, 25), sys.argv[1:]):
        folder = root / str(version)
        folder.mkdir()
        args = [java, "-cp", tmp, "RuntimeProperties", str(folder)]
        subprocess.run(args, check=True)
        runs.append((folder, args))
    print("file raw raw-HC9 normalized unique-HC9 shared shared-HC9")
    rows = []
    for name in ("logging.properties", "net.properties", "jaxp.properties", "java.security"):
        rows.append(measure([folder / name for folder, _ in runs]))
        print(name, *rows[-1])
    print("total", *map(sum, zip(*rows)))
    for folder, args in runs:
        subprocess.run([*args, "verify"], check=True)
    print("PASS Properties.load round trip")
    if mode == "--write":
        destination.mkdir(parents=True, exist_ok=True)
        for name, block in bundles.items():
            (destination / (name + ".lz4")).write_bytes(block)
            print(f"Wrote {name}.lz4 ({len(block)} bytes)")
    elif mode == "--check":
        print("PASS bundled logging, network and XML settings")
