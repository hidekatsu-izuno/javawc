"""Extract the ASCII Unicode name database used by OpenJDK Character.getName.

Usage: python3 tools/character-names.py /path/to/openjdk-25

Source: OpenJDK java.base/java/lang/uniName.dat (derived from UnicodeData.txt
by build.tools.generatecharacter.CharacterName). See java.lang.CharacterName
for its offset format. Only Unicode name data is used. No classes are exported.
"""
import struct
import sys
import zlib
from pathlib import Path
from zipfile import ZipFile


def names(home):
    with ZipFile(home / 'jmods/java.base.jmod') as archive:
        raw = zlib.decompress(archive.read('classes/java/lang/uniName.dat'))
    size, _, count, offset_len = struct.unpack('>IIII', raw[:16])
    assert len(raw) == size + 16
    offsets = iter(raw[16:16 + offset_len])
    cursor = 16 + offset_len
    point = 0
    for _ in range(count):
        length = next(offsets)
        if length == 0:
            length = next(offsets)
            point = next(offsets) << 16 | next(offsets) << 8 | next(offsets)
        else:
            point += 1
        name = raw[cursor:cursor + length]
        assert name.isascii() and b'\n' not in name
        yield point, name
        cursor += length
    assert cursor == len(raw) and next(offsets, None) is None


if __name__ == '__main__':
    source = Path(sys.argv[1])
    data = bytearray()
    for point, name in names(source):
        data.extend(f'{point:X}\t'.encode('ascii') + name + b'\n')
    dest = Path(__file__).resolve().parents[1] / 'src/runtime_data/character-names-25.zlib'
    dest.write_bytes(zlib.compress(data, 9))
