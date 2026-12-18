"""Run via tools/low-load python3 tools/calendar-names.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

if len(sys.argv) != 6:
    sys.exit(__doc__)
root = Path(__file__).resolve().parents[1]
data = root / "src/runtime_data"
with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    generators = root / "tests/generators"
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", "-d", tmp,
                    generators / "CalendarNames.java", generators / "LocaleQualifiers.java"], check=True)
    archive = folder / "names.zip"
    with zipfile.ZipFile(data / "locale-qualifiers.zip") as base, zipfile.ZipFile(archive, "w") as target:
        for release, java in zip(["8", "11", "17", "21", "25"], sys.argv[1:]):
            name = release + ".tsv"
            headers = folder / "headers"
            headers.write_bytes(b"".join(row[2:] for row in base.read(name).splitlines(True)
                                         if row.startswith(b"@\t")))
            text = subprocess.check_output([java, "-Xmx512m", "-Duser.language=en", "-Duser.country=US",
                "-cp", tmp, "CalendarNames", "1.8" if release == "8" else release, headers])
            assert all(row.count(b"\t") == 2 for row in text.splitlines())
            target.writestr(zipfile.ZipInfo(name), text, zipfile.ZIP_DEFLATED, 9)
            print(release, len(text), flush=True)
    (data / "calendar-names.zip").write_bytes(archive.read_bytes())
