"""Run via tools/low-load python3 tools/locale-qualifiers.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import zipfile

if len(sys.argv) != 6:
    sys.exit(__doc__)
root = Path(__file__).resolve().parents[1]
data = root / "src/runtime_data"
keys = {"V:JP", "V:TH", "V:NY", "V:EURO", "V:POSIX", "xx-zzzzzzz"}
# Extension labels use locale resources without the English fallback of
# Currency.getDisplayName and Locale.getDisplayCountry.
for archive, pattern, template in (
    ("currency.zip", rb"^C\t([A-Z]{3})\t", "cu-{}"),
    ("locale-display.zip", rb"^C\t([A-Z]{2})\t", "rg-{}zzzz"),
):
    with zipfile.ZipFile(data / archive) as table:
        for member in table.namelist():
            keys.update(template.format(code.decode().lower()) for code in
                        re.findall(pattern, table.read(member), re.MULTILINE))
# Extract candidate codes only. Each reference VM supplies its own translations.
with zipfile.ZipFile(Path(sys.argv[-1]).resolve().parents[1] / "lib/src.zip") as source:
    meta = source.read("java.base/sun/util/cldr/CLDRBaseLocaleDataMetaInfo.java").decode()
    keys.update("tz-" + k for k in re.findall(r'tzCanonicalIDMap\.put\("([a-z0-9]{3,8})"', meta))
    for path in source.namelist():
        if not re.search(r"/LocaleNames(?:_\w+)?\.java$", path):
            continue
        text = source.read(path).decode()
        for k in re.findall(r'\{\s*"([^"]+)"\s*,', text):
            if re.fullmatch("[A-Z][a-z]{3}", k):
                keys.add("S:" + k)
            elif k.startswith("%%"):
                keys.add("V:" + k[2:])
            elif re.fullmatch(r"key\.[a-z0-9]{2}", k):
                keys.add(k[4:] + "-zzzzzzz")
            elif re.fullmatch(r"type\.[a-z0-9]{2}\.[a-z0-9]{3,8}(-[a-z0-9]{3,8})*", k):
                keys.add(k[5:].replace(".", "-"))

def write_profile(target, name, text):
    # Time-zone names are much larger than the other qualifiers. Let the
    # runtime load them only for a Unicode "tz" extension.
    rows = text.splitlines(keepends=True)
    for zone in (False, True):
        member = ("tz-" if zone else "") + name
        subset = b"".join(row for row in rows if row.startswith(b"@\t")
                          or row.startswith(b"Q\ttz-") == zone)
        target.writestr(zipfile.ZipInfo(member), subset, zipfile.ZIP_DEFLATED, 9)


def generate(java, release, parents, folder, codes):
    # The JDK 25 provider retains generic zone names for every locale.
    # Bound that cache by starting a fresh VM for each group of locales.
    headers = folder / "headers"
    def chain(key):
        return chain(parents[key]) + (key,) if parents[key] else (key,)
    ordered = sorted(parents, key=chain)
    size = 96 if release == "25" else len(ordered)
    sections = {}
    for start in range(0, len(ordered), size):
        group = ordered[start:start + size]
        required = dict.fromkeys(parent for key in group for parent in chain(key))
        headers.write_text("".join(f"{k}\t{parents[k]}\n" for k in required))
        text = subprocess.check_output([java, "-Xmx768m", "-Duser.language=en", "-Duser.country=US",
            "-cp", folder, "LocaleQualifiers", "1.8" if release == "8" else release, codes, headers])
        assert all(row.count(b"\t") == 2 for row in text.splitlines())
        for section in text.removeprefix(b"@\t").split(b"\n@\t"):
            key = section.split(b"\t", 1)[0].decode()
            sections[key] = b"@\t" + section.rstrip(b"\n") + b"\n"
        print(release, len(sections), "/", len(parents), flush=True)
    return b"".join(sections[k] for k in sorted(parents, key=lambda k: len(chain(k))))


with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    codes = folder / "codes"
    codes.write_text("\n".join(sorted(keys)) + "\n")
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", "-d", tmp,
                    root / "tests/generators/LocaleQualifiers.java"], check=True)
    archive = folder / "names.zip"
    with zipfile.ZipFile(data / "locale-display.zip") as base, zipfile.ZipFile(archive, "w") as target:
        for release, java in zip(["8", "11", "17", "21", "25"], sys.argv[1:]):
            name = release + ".tsv"
            parents = dict(row[2:].split("\t") for row in base.read(name).decode().splitlines()
                           if row.startswith("@\t"))
            text = generate(java, release, parents, folder, codes)
            write_profile(target, name, text)
            print(release, len(parents), len(text), flush=True)
    (data / "locale-qualifiers.zip").write_bytes(archive.read_bytes())
