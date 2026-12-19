#!/usr/bin/env python3
"""Bundle per-release OpenJDK collator-*.zip archives into one deduplicated archive.

Usage:
    python3 tools/collator-bundle.py src/runtime_data/collator.zip \
        8:collator-8.zip 11:collator-11.zip 17:collator-17.zip \
        21:collator-21.zip 25:collator-25.zip
"""

import hashlib
import struct
import sys
import zipfile

MAGIC = b"JCOL"
VERSION = 1


def parse_collator(data: bytes):
    pos = 0
    length = len(data)

    def u32() -> int:
        nonlocal pos
        if pos + 4 > length:
            raise ValueError("unexpected EOF reading u32")
        val = struct.unpack_from(">I", data, pos)[0]
        pos += 4
        return val

    def skip_text() -> None:
        nonlocal pos
        n = u32()
        end = pos + n * 2
        if end > length:
            raise ValueError("unexpected EOF reading text")
        pos = end

    table_count = u32()
    tables = []
    for _ in range(table_count):
        start = pos
        skip_text()  # rules
        pos += 6  # french(1), reorder(1), max_secondary(2), max_tertiary(2)
        if pos > length:
            raise ValueError("unexpected EOF reading table header")
        while True:
            cp = u32()
            if cp == 0xFFFFFFFF:
                break
            pos += 4  # weight
        exp_count = u32()
        for _ in range(exp_count):
            n = u32()
            pos += n * 4
        con_count = u32()
        for _ in range(con_count):
            cand_count = u32()
            for _ in range(cand_count):
                skip_text()
                pos += 5  # weight(4) + forward(1)
        if pos > length:
            raise ValueError("unexpected EOF inside table")
        tables.append(data[start:pos])

    profiles = data[pos:]
    return tables, profiles


def verify_roundtrip(bundle_bytes: bytes, expected: dict[int, bytes]) -> None:
    pos = 0
    if bundle_bytes[:4] != MAGIC or bundle_bytes[4] != VERSION:
        raise ValueError("invalid bundle header")
    pos = 5

    def u32() -> int:
        nonlocal pos
        val = struct.unpack_from(">I", bundle_bytes, pos)[0]
        pos += 4
        return val

    # Parse pool using the same table parser by constructing a fake 0-profile stream
    pool_tables, rest = parse_collator(bundle_bytes[pos:])
    pos = len(bundle_bytes) - len(rest)

    release_count = u32()
    if release_count != len(expected):
        raise ValueError(f"release count mismatch: {release_count} != {len(expected)}")

    for _ in range(release_count):
        release = u32()
        tcount = u32()
        tids = [u32() for _ in range(tcount)]
        # Parse profiles section length
        pstart = pos
        pcount = u32()
        for _ in range(pcount):
            n = u32()
            pos += n * 2 + 4 + 3
        profiles_raw = bundle_bytes[pstart:pos]

        rebuilt = bytearray()
        rebuilt += struct.pack(">I", len(tids))
        for tid in tids:
            rebuilt += pool_tables[tid]
        rebuilt += profiles_raw
        if bytes(rebuilt) != expected[release]:
            raise ValueError(f"roundtrip mismatch for Java {release}")

    if pos != len(bundle_bytes):
        raise ValueError(f"trailing bytes in bundle: {len(bundle_bytes) - pos}")


def main() -> int:
    if len(sys.argv) < 3:
        sys.stderr.write(__doc__ or "")
        return 2

    out_path = sys.argv[1]
    inputs = []
    for spec in sys.argv[2:]:
        rel_str, zip_path = spec.split(":", 1)
        inputs.append((int(rel_str), zip_path))

    pool_index: dict[bytes, int] = {}
    pool_tables: list[bytes] = []
    releases: list[tuple[int, list[int], bytes]] = []
    expected: dict[int, bytes] = {}

    for release, zip_path in inputs:
        with zipfile.ZipFile(zip_path, "r") as zf:
            raw = zf.read("collator")
        expected[release] = raw
        tables, profiles = parse_collator(raw)
        ids = []
        for table in tables:
            digest = hashlib.sha256(table).digest()
            tid = pool_index.get(digest)
            if tid is None:
                tid = len(pool_tables)
                pool_index[digest] = tid
                pool_tables.append(table)
            ids.append(tid)
        releases.append((release, ids, profiles))

    out = bytearray()
    out += MAGIC
    out.append(VERSION)
    out += struct.pack(">I", len(pool_tables))
    for table in pool_tables:
        out += table
    out += struct.pack(">I", len(releases))
    for release, ids, profiles in releases:
        out += struct.pack(">II", release, len(ids))
        for tid in ids:
            out += struct.pack(">I", tid)
        out += profiles

    bundle_bytes = bytes(out)
    verify_roundtrip(bundle_bytes, expected)

    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        info = zipfile.ZipInfo("collator")
        info.compress_type = zipfile.ZIP_DEFLATED
        zf.writestr(info, bundle_bytes)

    print(
        f"Wrote {out_path}: {len(pool_tables)} unique tables for {len(releases)} releases "
        f"(raw {len(bundle_bytes):,} B)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
