"""Run tools/low-load python3 tools/zone-parse-names.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from pathlib import Path
import subprocess
import sys
import tempfile

profiles = (8, 11, 17, 21, 25)
if len(sys.argv) != len(profiles) + 1:
    sys.exit(__doc__)

# DateFormatSymbols has a lookup order distinct from TimeZone.getAvailableIDs.
# Query the parser to disambiguate abbreviations with several candidate zones.
source = r"""
import java.text.*;
import java.util.*;

class ParseNames {
    public static void main(String[] args) {
        if (!System.getProperty("java.specification.version").equals(args[0]))
            throw new IllegalArgumentException("Expected Java " + args[0]);
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        SimpleDateFormat parser = new SimpleDateFormat("z", Locale.US);
        Set<String> seen = new TreeSet<>(String.CASE_INSENSITIVE_ORDER);
        for (String[] row : DateFormatSymbols.getInstance(Locale.US).getZoneStrings()) {
            for (int i = 1; i <= 4; i++) {
                String name = row[i];
                if (name == null || name.isEmpty() || name.startsWith("GMT") || !seen.add(name))
                    continue;
                parser.setTimeZone(TimeZone.getTimeZone("GMT"));
                ParsePosition pos = new ParsePosition(0);
                if (parser.parse(name, pos) == null || pos.getIndex() != name.length()) continue;
                TimeZone zone = parser.getTimeZone();
                // Use the matching style, not the DST in force on the parse date.
                int dst = 0;
                if (name.equalsIgnoreCase(zone.getDisplayName(true, TimeZone.LONG, Locale.US))
                        || name.equalsIgnoreCase(zone.getDisplayName(true, TimeZone.SHORT, Locale.US))) {
                    if (!name.equalsIgnoreCase(zone.getDisplayName(false, TimeZone.LONG, Locale.US))
                            && !name.equalsIgnoreCase(zone.getDisplayName(false, TimeZone.SHORT, Locale.US)))
                        dst = zone.getDSTSavings();
                }
                System.out.println(name + "\t" + zone.getID() + "\t" + dst);
            }
        }
    }
}
"""
rows = {}
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "ParseNames.java"
    path.write_text(source)
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", str(path)], check=True)
    for release, java in zip(profiles, sys.argv[1:]):
        version = "1.8" if release == 8 else str(release)
        output = subprocess.check_output([java, "-Xmx128m", "-Dfile.encoding=UTF-8",
                                         "-cp", tmp, "ParseNames", version], encoding="utf-8")
        for line in output.splitlines():
            rows.setdefault(line, []).append(str(release))
table = Path(__file__).resolve().parents[1] / "src/runtime_data/english-zone-parse.tsv"
with table.open("w", encoding="utf-8") as out:
    print("# English name\tZone ID\tDaylight milliseconds\tJava profiles", file=out)
    for row, releases in sorted(rows.items()):
        print(row, ",".join(releases), sep="\t", file=out)
