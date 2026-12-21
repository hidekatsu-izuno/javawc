"""Compare every packed name and reverse lookup with the reference exports."""
from functools import lru_cache
from pathlib import Path
import struct
import sys
import zlib

from zone_names import VERSIONS, extra_profiles, read, release_rows


def varints(buf):
    number = bits = 0
    for b in buf:
        number |= (b & 127) << bits
        if b < 128:
            yield number
            number = bits = 0
        else:
            bits += 7
    assert bits == 0


def verify(source, archive):
    buf = archive.read_bytes()
    length = struct.unpack_from("<I", buf)[0]
    header = zlib.decompress(buf[4:4 + length]).split(b"\n")
    data = memoryview(buf)[4 + length:]
    zones = header[0].split(b"\t")
    lookup = {name: i for i, name in enumerate(zones)}
    pages = [zlib.decompress(data[int(off):]).split(b"\n") for off in header[1].split(b",")]
    labels = [b""] + [name for page in pages for name in page]
    table = {}
    for line in header[2:]:
        mask, key, refs = line.split(b"\t")
        mask = int(mask, 16)
        assert 0 < mask < 32
        for bit, version in enumerate(VERSIONS):
            if mask & (1 << bit):
                assert (version, key) not in table
                table[version, key] = list(map(int, refs.split(b",")))

    @lru_cache(maxsize=8192)
    def decode(off):
        parent = struct.unpack_from("<i", data, off)[0]
        values = decode(parent).copy() if parent >= 0 else [0] * len(zones)
        encoded = iter(varints(zlib.decompress(data[off + 4:])))
        pos, value = -1, 0
        for gap in encoded:
            pos += gap
            delta = next(encoded)
            value += (delta >> 1) ^ -(delta & 1)
            values[pos] = value
        return values

    for version in VERSIONS:
        shown = matched = 0
        entries = read(source / f"{version}.gz")
        expected_tags = {row.split(b"\t")[0] for row in release_rows("date-format.zip", "date-format-", version)}
        assert set(entries) == expected_tags, (version, len(entries), len(expected_tags))
        for key, rows in extra_profiles(version):
            cols = [decode(off) for off in table.pop((version, key))]
            for zone, names in rows.items():
                assert [labels[col[lookup[zone]]] for col in cols] == names, (version, key, zone)
        for tag, original in entries.items():
            cols = [decode(off) for off in table.pop((version, b"F" + tag))]
            seen = set()
            for i, zone in enumerate(zones):
                row = original.get(b"F" + zone)
                names = [labels[col[i]] for col in cols[:6]]
                if row is None:
                    assert not any(names)
                    continue
                assert row == b"\t".join(names), (version, tag, zone)
                for j, name in enumerate(names):
                    if not name:
                        continue
                    shown += 1
                    key = (b"S" if j % 2 else b"L") + name
                    target = original.get(key)
                    if target is None:
                        assert cols[j + 6][i] == 0
                    else:
                        dest, kind = target.split(b"\t")
                        expected = 1 + lookup[dest] * 2 + (int(kind) in (0, 2))
                        assert cols[j + 6][i] == expected, (version, tag, key)
                        seen.add(key)
            assert len(seen) == sum(not key.startswith(b"F") for key in original)
            matched += len(seen)
        print(version, len(entries), shown, matched, flush=True)
        del entries
    assert not table


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Verification requires Python assertions")
    verify(Path(sys.argv[1]), Path(sys.argv[2]))
