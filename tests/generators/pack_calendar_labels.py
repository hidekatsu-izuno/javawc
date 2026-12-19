"""Pack grouped calendar-era TSV into shared string offsets and locale indices."""
from pathlib import Path
import struct
import sys

data = Path(__file__).resolve().parents[2] / 'src/runtime_data'
versions = (8, 11, 17, 21, 25)
pool = bytearray()
offsets = {}
tables = [{}, {}, {}, {}]
styles = {}
zero_eras = {}
era_pairs = {}
indices = {}

def intern(table, labels):
    packed = bytearray()
    for label in labels:
        assert '\0' not in label
        if label not in offsets:
            offsets[label] = len(pool)
            pool.extend(label.encode('utf-8') + b'\0')
        packed.extend(struct.pack('<H', offsets[label]))
    return table.setdefault(bytes(packed), len(table))


for line in Path(sys.argv[1]).read_text(encoding='utf-8').splitlines():
    groups, *values = line.split('\t')
    zeros = intern(zero_eras, values[-12:])
    values = values[:-12]
    assert len(values) in (136, 196)
    months = values[-72:]
    by_style = bytes(intern(tables[3], months[i:i+12]) for i in range(0, 72, 12))
    eras = intern(tables[0], values[:60])
    names = intern(tables[1], values[-76:-72])
    overrides = intern(tables[2], values[60:-76]) if len(values) == 196 else 0
    months_index = styles.setdefault(by_style, len(styles))
    assert eras < 256 and names < 1024 and overrides < 64 and months_index < 256
    pair = bytes((eras, zeros))
    era_id = era_pairs.setdefault(pair, len(era_pairs))
    row = struct.pack('<BHB', era_id, names | (overrides << 10), months_index)
    for group in groups.split(';'):
        releases, tags = group.split(':')
        for version in map(int, releases.split(',')):
            assert (version == 8) == (len(values) == 196)
            for tag in tags.split(','):
                assert (version, tag) not in indices
                indices[version, tag] = row

# Offsets point to the string pool, four dictionaries and a style map, then one index
# per release in the same order as its date-format TSV.
chunks = [pool] + [b''.join(table) for table in tables] + [b''.join(styles)]
import zipfile

def read_date_format_tags(version):
    tsv = data / f'date-format-{version}.tsv'
    if tsv.exists():
        return [line.split('\t', 1)[0] for line in tsv.read_text(encoding='utf-8').splitlines()]
    bit = 1 << versions.index(version)
    with zipfile.ZipFile(data / 'date-format.zip') as zf:
        tags = []
        for line in zf.read('date-format-releases.tsv').decode('utf-8').splitlines():
            mask, rest = line.split('\t', 1)
            if int(mask, 16) & bit:
                tags.append(rest.split('\t', 1)[0])
        return tags

for version in versions:
    tags = read_date_format_tags(version)
    chunks.append(b''.join(indices.pop((version, tag)) for tag in tags))
assert not indices
# Preserve the four-byte locale record even when one era row has several
# distinct provider labels for era zero.
chunks.extend([b''.join(era_pairs), b''.join(zero_eras)])
output = bytearray(4 * len(chunks))
for i, chunk in enumerate(chunks):
    struct.pack_into('<I', output, 4 * i, len(output))
    output.extend(chunk)
(data / 'calendar-labels.bin').write_bytes(output)
print(len(output), 'bytes,', len(offsets), 'labels')
