"""Write RFC 3491 Nameprep classifications and mapping data from RFC 3454."""
import stringprep as prep
from itertools import groupby
from pathlib import Path

# NFKC is performed separately by the runtime.
def entry(cp):
    c = chr(cp)
    if prep.in_table_a1(c):
        return 'U'
    if prep.in_table_b1(c):
        return 'M'
    if any(check(c) for check in (
        prep.in_table_c12, prep.in_table_c22, prep.in_table_c3,
        prep.in_table_c4, prep.in_table_c5, prep.in_table_c6,
        prep.in_table_c7, prep.in_table_c8, prep.in_table_c9
    )):
        return 'X'
    flag = 'R' if prep.in_table_d1(c) else 'L' if prep.in_table_d2(c) else '-'
    mapped = prep.map_table_b2(c)
    if c != mapped and not any(prep.in_table_a1(m) for m in mapped):
        return flag + ' ' + ' '.join(f'{ord(m):x}' for m in mapped)
    return flag


path = Path(__file__).resolve().parents[1] / 'src/runtime_data/nameprep.txt'
with path.open('w', encoding='ascii') as out:
    for value, points in groupby(range(0x110000), entry):
        last = next(points)
        for last in points:
            pass
        print(f'{last:x} {value}', file=out)
