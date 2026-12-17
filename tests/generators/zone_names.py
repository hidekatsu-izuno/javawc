"""Share zone labels and name columns across OpenJDK locales and releases."""
import gzip
import hashlib
from pathlib import Path
import struct
import sys
import zlib


def read(path):
    tables = {}
    with gzip.open(path, "rb") as source:
        for line in source:
            kind, rest = line.rstrip(b"\n").split(b"\t", 1)
            if kind == b"@":
                table = tables[rest] = {}
            else:
                name, value = rest.split(b"\t", 1)
                table[kind + name] = value
    return tables


def put_varint(out, value):
    while value >= 128:
        out.append(128 | (value & 127))
        value >>= 7
    out.append(value)


def delta(column, base):
    # Gaps between changed zone indices, then signed differences between
    # consecutive dictionary indices. Both are usually small.
    data = bytearray()
    previous, last = -1, 0
    for i in range(max(len(column), len(base))):
        value = column[i] if i < len(column) else 0
        if value != (base[i] if i < len(base) else 0):
            put_varint(data, i - previous)
            put_varint(data, (value - last) * 2 if value >= last else (last - value) * 2 - 1)
            previous, last = i, value
    return data


def pack(source, destination):
    zones, labels, offsets = {}, {}, {}
    blocks = bytearray()
    index = []

    def intern(column, bases):
        while column and column[-1] == 0:
            column.pop()
        digest = hashlib.sha256(struct.pack(f"<{len(column)}I", *column)).digest()
        if digest not in offsets:
            best, parent, depth = delta(column, []), -1, 0
            for (offset, levels), base in bases:
                if levels >= 5:
                    continue
                patch = delta(column, base)
                if len(patch) < len(best):
                    best, parent, depth = patch, offset, levels + 1
            offsets[digest] = len(blocks), depth
            blocks.extend(struct.pack("<i", parent) + zlib.compress(best, 9))
        return offsets[digest], column

    previous = {}
    for version in (8, 11, 17, 21, 25):
        tables = read(source / f"{version}.gz")
        current = {}
        for tag in sorted(tables, key=lambda t: (t != b"en", t != b"und", len(t), t)):
            table = tables[tag]
            rows = sorted((k[1:], v.split(b"\t")) for k, v in table.items() if k.startswith(b"F"))
            for name, names in rows:
                assert len(names) == 6
                zones.setdefault(name, len(zones))
            columns = [[0] * len(zones) for _ in range(12)]
            for name, names in rows:
                for col, label in enumerate(names):
                    if not label:
                        continue
                    columns[col][zones[name]] = labels.setdefault(label, len(labels) + 1)
                    target = table.get((b"S" if col % 2 else b"L") + label)
                    if target is not None:
                        zone, kind = target.split(b"\t")
                        # Zero means no match. Store the reference parser's
                        # chosen zone and whether it prefers the later offset.
                        later = int(kind) in (0, 2)
                        columns[col + 6][zones[name]] = 1 + 2 * zones.setdefault(zone, len(zones)) + later
            candidates = [previous.get(tag), current.get(tag.split(b"-")[0]),
                          current.get(b"und"), current.get(b"en")]
            refs = []
            for i, column in enumerate(columns):
                bases = [t[i] for t in candidates if t]
                if i % 6 >= 2:
                    bases.append(refs[i - 2])
                refs.append(intern(column, bases))
            current[tag] = refs
            index.append(b"%d:%s\t" % (version, tag) +
                         b",".join(str(ref[0][0]).encode() for ref in refs))
        previous = current
        del tables
        print(version, len(zones), len(labels), len(blocks), flush=True)

    pages = []
    strings = list(labels)
    for start in range(0, len(strings), 512):
        pages.append(str(len(blocks)).encode())
        blocks.extend(zlib.compress(b"\n".join(strings[start:start + 512]), 9))
    header = zlib.compress(b"\t".join(zones) + b"\n" + b",".join(pages) + b"\n" +
                           b"\n".join(sorted(index)), 9)
    destination.write_bytes(struct.pack("<I", len(header)) + header + blocks)


if __name__ == "__main__":
    pack(Path(sys.argv[1]), Path(sys.argv[2]))
