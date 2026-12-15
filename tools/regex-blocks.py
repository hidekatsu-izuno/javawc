"""Pass the 8, 11, 17, 21 and 25 OpenJDK Character.java files or JDK homes."""
from pathlib import Path
import re
import sys
from zipfile import ZipFile


def character(path):
    if path.is_dir():
        with ZipFile(path / "lib/src.zip") as z:
            source, = [p for p in z.namelist() if p.endswith("java/lang/Character.java")]
            text = z.read(source).decode()
    else:
        text = path.read_text()
    return re.sub(r"//[^\n]*", "", text)


def ranges(data, kind):
    # JDK 8 puts the array brackets after the field name.
    start_text = data.replace("Starts[]", "Starts").split(kind + "Starts = {")[1].split("};")[0]
    starts = [int(n, 16) for n in re.findall(r"0[xX]\w+", start_text)]
    names = re.findall(r"\w+", data.split("[] " + kind + "s = {")[1].split("};")[0])
    assert len(starts) == len(names) and starts[0] == 0 and starts == sorted(set(starts)), (kind, len(starts), len(names), names[-5:], starts[-5:])
    return list(zip(names, starts, starts[1:] + [0x110000]))


versions = (8, 11, 17, 21, 25)
sources = {v: character(Path(p)) for v, p in zip(versions, sys.argv[1:], strict=True)}
out = Path(__file__).resolve().parents[1] / "src/runtime_data"
blocks = {}
scripts = {}
tables = {}
for version, data in sources.items():
    aliases = {}
    for name, args in re.findall(r"UnicodeBlock\s+(\w+)\s*=\s*new UnicodeBlock\(([^;]+)\);", data):
        aliases[name] = re.findall(r'"([^"]+)"', args)
        assert name in aliases[name], name
    for block, start, end in ranges(data, "block"):
        if block != "null":
            key = (start, end - 1, *aliases[block])
            blocks.setdefault(key, []).append(version)
    tables[version] = ranges(data, "script")
    aliases = re.findall(r'aliases.put\("(\w+)",\s*(\w+)\)', data)
    for name, _, _ in tables[version]:
        key = (name, *(a for a, script in aliases if script == name))
        scripts.setdefault(key, set()).add(version)

# A few blocks changed extent. Prefer the most recent applicable definition.
rows = []
for (lo, hi, *names), releases in sorted(blocks.items(), key=lambda item: (-item[1][0], item[0][0])):
    assert releases == [v for v in versions if releases[0] <= v <= releases[-1]]
    rows.append(f"{releases[0]}\t{lo:x}\t{hi:x}\t" + "\t".join(names))
(out / "regex-blocks.tsv").write_text("\n".join(rows) + "\n", encoding="ascii")

rows = []
ids = {}
for key, releases in sorted(scripts.items()):
    assert key[0] not in ids and releases == {v for v in versions if v >= min(releases)}, key
    ids[key[0]] = len(ids)
    rows.append("\t".join([str(min(releases)), *key]))
assert len(ids) < 256
(out / "regex-scripts.tsv").write_text("\n".join(rows) + "\n", encoding="ascii")
for version, entries in tables.items():
    packed = b"".join(((cp << 8) | ids[name]).to_bytes(4, "big") for name, cp, _ in entries)
    (out / f"regex-scripts-{version}.bin").write_bytes(packed)
