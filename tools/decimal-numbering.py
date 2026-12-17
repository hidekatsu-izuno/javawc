"""Run with tools/low-load python3 tools/decimal-numbering.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from pathlib import Path
import subprocess
import sys
import tempfile

if len(sys.argv) != 6:
    sys.exit(__doc__)

# Only contiguous BMP digits can be represented by DecimalFormatSymbols.getZeroDigit().
source = """
import java.text.DecimalFormatSymbols;
import java.util.*;
class Numbering {
    static String symbols(Locale locale, String nu) {
        DecimalFormatSymbols s = DecimalFormatSymbols.getInstance(
            new Locale.Builder().setLocale(locale).setUnicodeLocaleKeyword("nu", nu).build());
        return new String(new char[]{s.getZeroDigit(),s.getGroupingSeparator(),s.getDecimalSeparator(),
            s.getPerMill(),s.getPercent(),s.getDigit(),s.getPatternSeparator(),s.getMinusSign(),
            s.getMonetaryDecimalSeparator()});
    }
    public static void main(String[] args) {
        if (!System.getProperty("java.specification.version").equals(args[0]))
            throw new IllegalArgumentException("Unexpected Java version");
        for (String nu : ("arab arabext bali beng cham deva fullwide gujr guru java kali khmr " +
                "knda lana lanatham laoo latn lepc limb mlym mong mtei mymr mymrshan mymrtlng " +
                "nkoo olck orya saur sinh sund talu tamldec telu thai tibt vaii").split(" ")) {
            String root = symbols(Locale.ROOT, nu);
            if (!nu.equals("latn") && root.charAt(0) == '0') continue;
            System.out.println(nu + "\\tund\\t" + root);
            if (!(nu.equals("latn") || nu.startsWith("arab"))) continue;
            for (Locale l : DecimalFormatSymbols.getAvailableLocales()) {
                if (!l.getVariant().isEmpty() || l.hasExtensions()) continue;
                String row = symbols(l, nu);
                if (!root.equals(row)) System.out.println(nu + "\\t" + l.toLanguageTag() + "\\t" + row);
            }
        }
    }
}
"""
rows = []
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp) / "Numbering.java"
    src.write_text(source)
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", str(src)], check=True)
    for version, java in zip(("1.8", "11", "17", "21", "25"), sys.argv[1:]):
        data = subprocess.check_output([java, "-Xmx192m", "-Dfile.encoding=UTF-8", "-cp",
                                        tmp, "Numbering", version], encoding="utf-8")
        rows.extend(version.removeprefix("1.") + "\t" + line for line in sorted(set(data.splitlines())))
path = Path(__file__).resolve().parents[1] / "src/runtime_data/decimal-numbering.tsv"
path.write_text("\n".join(rows) + "\n", encoding="utf-8")
