"""Run with tools/low-load python3 tools/chrono-field-names.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from collections import defaultdict
from pathlib import Path
import subprocess
import sys
import tempfile

releases = (8, 11, 17, 21, 25)
if len(sys.argv) != 6:
    sys.exit(__doc__)
source = """
import java.time.temporal.ChronoField;
import java.util.*;
class FieldNames {
    public static void main(String[] args) {
        if (!System.getProperty("java.specification.version").equals(args[0]))
            throw new IllegalArgumentException("Unexpected Java version");
        for (Locale locale : Locale.getAvailableLocales()) {
            StringBuilder row = new StringBuilder(locale.toLanguageTag());
            for (ChronoField field : ChronoField.values()) {
                String text = field.getDisplayName(locale);
                row.append('\t');
                if (!text.equals(field.toString())) row.append(text);
            }
            row.append('\t').append(java.time.temporal.IsoFields.WEEK_OF_WEEK_BASED_YEAR.getDisplayName(locale));
            System.out.println(row);
        }
    }
}
"""
root = Path(__file__).resolve().parents[1] / "src/runtime_data"
rows = []
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "FieldNames.java"
    path.write_text(source)
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", str(path)], check=True)
    for release, java in zip(releases, sys.argv[1:]):
        version = "1.8" if release == 8 else str(release)
        result = subprocess.check_output([java, "-Xmx256m", "-Dfile.encoding=UTF-8",
            "-cp", tmp, "FieldNames", version], encoding="utf8")
        groups = defaultdict(set)
        for row in result.splitlines():
            tag, fields = row.split("\t", 1)
            groups[fields].add(tag)
        for fields, tags in sorted(groups.items()):
            rows.append(f"{release}\t{','.join(sorted(tags))}\t{fields.rstrip()}\n")
(root / "chrono-field-names.tsv").write_text("".join(rows), encoding="utf8")
