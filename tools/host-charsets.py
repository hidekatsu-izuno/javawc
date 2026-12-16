"""Pack HostCharsets dumps using shared Java DBCS rows and linear intervals.

Pass a JDK25 DoubleByteCharsets dump of x-IBM942C x-IBM949C GBK x-IBM950,
then HostCharsets dumps (8, 11, 17, 21, 25) of x-IBM{300,834,930,933,935,937,939,1364}.
"""
from pathlib import Path
import struct
import sys

NONE = 65535
BASE = {"300": "x-IBM942C", "834": "x-IBM949C", "935": "GBK", "937": "x-IBM950"}
PARENT = {"930": "300", "939": "300", "933": "834", "1364": "933"}

def read(path, host):
    with path.open("rb") as f:
        while line := f.readline():
            name, stream, avg_d, avg_e, *aliases = line.decode().strip().split("\t")
            data = struct.unpack(">131328H", f.read(262656))
            forward = list(data[:256] + data[512:65792])
            if host:
                assert (avg_d, avg_e) in (("0.5","2.0"), ("0.5","4.0"))
                # SI followed by a byte in SBCS is not one double-byte character.
                for b in [14,15]:
                    forward[b*256:(b+1)*256] = [NONE]*256
            yield name, (forward, data[65792:], stream, aliases)

def digest(values):
    h = 0
    for v in values:
        h = (h*16777619+v) & 0xffffffffffffffff
    return h

def pack(items):
    return struct.pack("<%dH" % len(items), *items)

def encode(values, original, base):
    # Each instruction is a destination and 14-bit count with a 2-bit
    # source selector. Literal blocks can bridge short unmapped gaps.
    out = bytearray()
    inverse = {v:i for i,v in enumerate(base) if v != NONE}
    i = 0
    pending = []
    def flush(end):
        if pending:
            out.extend(pack([end-len(pending),len(pending)]+pending))
            pending.clear()
    while i < len(values):
        if values[i] == original[i]:
            flush(i)
            i += 1
            continue
        best = 0
        for mode, start in [(1, values[i]), (2, inverse.get(values[i]))]:
            if start is None:
                continue
            n = 0
            while i+n<len(values) and n<16383 and start+n<65536:
                if values[i+n] != (start+n if mode==1 else base[start+n]):
                    break
                n += 1
            if n>best:
                best, source, code = n,start,mode
        if best>=4:
            flush(i)
            out.extend(pack([i, best|(code<<14), source]))
            i+=best
        else:
            pending.append(values[i])
            i+=1
    flush(i)
    return out

base, *dumps = map(Path, sys.argv[1:])
assert len(dumps)==5 and all(f.read_bytes()==dumps[0].read_bytes() for f in dumps[1:])
bases = dict(read(base,False))
records = dict(read(dumps[0],True))
root = Path(__file__).resolve().parents[1]/"third_party/encoding_rs/data"
with (root/"host.bin").open("wb") as binary, (root/"host.tsv").open("w") as index:
    for name, (values, reverse, stream, aliases) in records.items():
        key = name.removeprefix("x-IBM")
        parent = "x-IBM"+PARENT[key] if key in PARENT else ""
        label = BASE.get(key,"")
        original = records[parent][0].copy() if parent else [NONE]*65536
        original[:256] = [NONE]*256
        data = encode(values,original,bases[label][0] if label else [])
        derived = [NONE]*65536
        for i,u in enumerate(values):
            if u!=NONE:
                derived[u]=i
        patch = pack([w for i,v in enumerate(reverse) if derived[i]!=v for w in [i,v]])
        print(name,stream,parent,label,binary.tell(),len(data),len(patch),digest(values),digest(reverse),*aliases,sep="\t",file=index)
        binary.write(data)
        binary.write(patch)
