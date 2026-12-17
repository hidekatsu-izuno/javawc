"""Run with tools/low-load python3 tools/zone-names.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

releases = (8, 11, 17, 21, 25)
if len(sys.argv) != len(releases) + 1:
    sys.exit(__doc__)
source = """
import java.time.ZoneId;
import java.time.format.TextStyle;
import java.util.*;
class ZoneNames {
    public static void main(String[] args) {
        if (!System.getProperty("java.specification.version").equals(args[0]))
            throw new IllegalArgumentException("Expected Java " + args[0]);
        Set<String> names = new TreeSet<>(ZoneId.getAvailableZoneIds());
        names.add("UT");
        for (int i = 1; i < args.length; i++) {
            Locale locale = Locale.forLanguageTag(args[i]);
            for (String id : names) {
                ZoneId zone = ZoneId.of(id);
                StringBuilder row = new StringBuilder(args[i]).append('\t').append(id);
                for (TextStyle style : TextStyle.values()) {
                    String value = zone.getDisplayName(style, locale);
                    row.append('\t');
                    if (!value.equals(id)) row.append(value);
                }
                System.out.println(row);
            }
        }
    }
}
"""
tags = "und en en-US en-GB en-CA en-AU ja zh zh-TW zh-Hant ko fr fr-CA de it es pt pt-BR ru ar hi nl pl sv tr".split()
root = Path(__file__).resolve().parents[1] / "src/runtime_data"
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "ZoneNames.java"
    path.write_text(source)
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", str(path)], check=True)
    with zipfile.ZipFile(Path(tmp) / "names.zip", "w") as archive:
        for release, java in zip(releases, sys.argv[1:]):
            version = "1.8" if release == 8 else str(release)
            result = subprocess.check_output([java, "-Xmx256m", "-Dfile.encoding=UTF-8",
                "-cp", tmp, "ZoneNames", version, *tags])
            for row in result.splitlines():
                assert len(row.split(b"\t")) == 8
            archive.writestr(zipfile.ZipInfo(str(release)), result, zipfile.ZIP_DEFLATED, 9)
    (root / "zone-names.zip").write_bytes((Path(tmp) / "names.zip").read_bytes())
