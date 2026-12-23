"""Pass the OpenJDK 11, 17, 21 and 25 java executables in that order."""
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]


def zones(java, version, classes):
    data = subprocess.check_output([
        java, "--add-exports=java.base/sun.util.cldr=ALL-UNNAMED",
        "-cp", classes, "LocaleZones", str(version)
    ], text=True)
    entries = dict(row.split() for row in data.splitlines())
    if len(entries) < 400:
        raise ValueError(f"unexpected CLDR zone table in {java}")
    return entries


versions = [11, 17, 21, 25]
if len(sys.argv) != 5:
    sys.exit(__doc__)
with tempfile.TemporaryDirectory() as classes:
    subprocess.run(["javac", "--release", "11", "-d", classes,
                    root / "tools/LocaleZones.java"], check=True)
    tables = [zones(java, version, classes) for java, version in zip(sys.argv[1:], versions)]
rows = []
for key in sorted(set().union(*tables)):
    ids = [table.get(key, "") for table in tables]
    value = ids[0] if len(set(ids)) == 1 else "|".join(ids)
    rows.append(f"{key} {value}\n")
(root / "src/runtime_data/locale-zones.txt").write_text("".join(rows), encoding="ascii")
