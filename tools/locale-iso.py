"""Extract fixed-width locale code tables from the OpenJDK 25 source archive."""
from pathlib import Path
import re
import sys
import zipfile

with zipfile.ZipFile(sys.argv[1]) as source:
    data = source.read("java.base/java/util/LocaleISOData.java").decode("utf-8")
data = re.sub(r"//[^\n]*", "", data)
pairs = re.findall(r'"([a-zA-Z]{2})"\s*\+\s*"([a-zA-Z]{3})"', data)
languages = [a + b for a, b in pairs if a.islower()]
countries = [a + b for a, b in pairs if a.isupper()]
former = re.findall(r'"([A-Z]{4})"', data)
assert (len(languages), len(countries), len(former)) == (188, 249, 31)
root = Path(__file__).resolve().parents[1] / "src/runtime_data"
for name, codes in [("languages", languages), ("countries", countries), ("former", former)]:
    assert codes == sorted(set(codes))
    (root / f"locale-iso-{name}.txt").write_bytes(("\n".join(codes) + "\n").encode("ascii"))
