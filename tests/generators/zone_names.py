"""Share zone labels and name columns across OpenJDK locales and releases."""
import gzip
import hashlib
from pathlib import Path
import struct
import sys
import zlib
import zipfile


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


VERSIONS = (8, 11, 17, 21, 25)
DATA = Path(__file__).resolve().parents[2] / "src/runtime_data"


def release_rows(archive, prefix, version):
    with zipfile.ZipFile(DATA / archive) as z:
        entry = prefix + "releases.tsv"
        if entry in z.namelist():
            bit = 1 << VERSIONS.index(version)
            for line in z.read(entry).splitlines():
                mask, row = line.split(b"\t", 1)
                if int(mask, 16) & bit:
                    yield row
        else:
            raw = prefix + str(version)
            yield from z.read(raw if raw in z.namelist() else raw + ".tsv").splitlines()


def extra_profiles(version):
    # ZoneId's standalone/narrow styles and legacy TimeZone's aliases
    # cannot be inferred from DateTimeFormatter. Share their actual labels.
    for kind, archive in ((b"Z", "zone-names.zip"), (b"T", "legacy-zone-names.zip")):
        tables = {}
        for row in release_rows(archive, "", version):
            tag, zone, *names = row.split(b"\t")
            assert len(names) == (6 if kind == b"Z" else 4)
            tables.setdefault(tag, {})[zone] = names
        for tag, rows in sorted(tables.items()):
            yield kind + tag, rows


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
    index = {}

    def record(tag, refs, bit):
        key = tag, tuple(ref[0][0] for ref in refs)
        index[key] = index.get(key, 0) | bit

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
    for slot, version in enumerate(VERSIONS):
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
            record(b"F" + tag, refs, 1 << slot)
        for key, rows in extra_profiles(version):
            for zone in rows:
                zones.setdefault(zone, len(zones))
            refs = []
            for i in range(len(next(iter(rows.values())))):
                column = [0] * len(zones)
                for zone, names in rows.items():
                    label = names[i]
                    if label:
                        column[zones[zone]] = labels.setdefault(label, len(labels) + 1)
                bases = [t[i] for t in (previous.get(key), current.get(key[:1] + b"en")) if t]
                display = current.get(key[1:])
                if display:
                    bases.append(display[(1, 0, 3, 2)[i] if key.startswith(b"T") else 4 + i // 2 % 2])
                refs.append(intern(column, bases))
            record(key, refs, 1 << slot)
            current[key] = refs
        previous = current
        del tables
        print(version, len(zones), len(labels), len(blocks), flush=True)

    pages = []
    strings = list(labels)
    for start in range(0, len(strings), 512):
        pages.append(str(len(blocks)).encode())
        blocks.extend(zlib.compress(b"\n".join(strings[start:start + 512]), 9))
    index = [b"%02x\t%s\t" % (mask, tag) + b",".join(str(off).encode() for off in refs)
             for (tag, refs), mask in index.items()]
    header = zlib.compress(b"\t".join(zones) + b"\n" + b",".join(pages) + b"\n" +
                           b"\n".join(sorted(index)), 9)
    destination.write_bytes(struct.pack("<I", len(header)) + header + blocks)


if __name__ == "__main__":
    if sys.argv[1] == "--locales":
        for version in VERSIONS:
            rows = release_rows("date-format.zip", "date-format-", version)
            (Path(sys.argv[2]) / f"{version}.tsv").write_bytes(b"\n".join(rows))
    else:
        pack(Path(sys.argv[1]), Path(sys.argv[2]))
