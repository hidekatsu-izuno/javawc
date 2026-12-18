"""Generate the runtime containment table from OpenJDK 8, 11, 17, 21 and 25."""
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
versions = ('8', '11', '17', '21', '25')
if len(sys.argv) != 6:
    sys.exit("Pass the five reference java executables in release order")
rows = {}
with tempfile.TemporaryDirectory() as work:
    subprocess.run(['javac', '--release', '8', '-Xlint:-options', '-d', work,
                    root / 'tools/CharsetContainment.java'], check=True)
    for release, java in zip(versions, sys.argv[1:]):
        output = subprocess.check_output([java, '-cp', work, 'CharsetContainment'], text=True)
        for line in output.splitlines():
            rows.setdefault(line, []).append(release)
with (root / 'src/runtime_data/charset-containment.tsv').open('w') as out:
    print('# releases\tcharset\tnull\tplatform charsets\tcustom charset names', file=out)
    for row, releases in sorted(rows.items()):
        print(','.join(releases), row, sep='\t', file=out)
