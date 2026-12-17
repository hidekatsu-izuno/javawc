"""Run with tools/low-load python3 tools/zone-ids.py JAVA8 JAVA11 JAVA17 JAVA21 JAVA25."""
from collections import defaultdict
from pathlib import Path
import subprocess
import sys
import tempfile

versions = (8, 11, 17, 21, 25)
if len(sys.argv) != len(versions) + 1:
    sys.exit(__doc__)
source = """
import java.time.ZoneId;
import java.util.*;
class Zones {
    public static void main(String[] args) {
        if (!System.getProperty("java.specification.version").equals(args[0]))
            throw new IllegalArgumentException("Expected Java " + args[0]);
        Set<String> regions = ZoneId.getAvailableZoneIds();
        for (String id : TimeZone.getAvailableIDs()) {
            boolean region = regions.remove(id);
            TimeZone zone = region ? TimeZone.getTimeZone(id)
                                   : TimeZone.getTimeZone(ZoneId.of(id, ZoneId.SHORT_IDS));
            System.out.println(id + " " + (region ? "region" : "alias") + " " + zone.getRawOffset());
        }
        if (!regions.isEmpty()) throw new AssertionError(regions);
    }
}
"""
groups = defaultdict(list)
profiles = defaultdict(dict)
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "Zones.java"
    path.write_text(source)
    subprocess.run(["javac", "--release", "8", "-Xlint:-options", str(path)], check=True)
    for version, java in zip(versions, sys.argv[1:]):
        release = "1.8" if version == 8 else str(version)
        output = subprocess.check_output([java, "-cp", tmp, "Zones", release], text=True)
        for line in output.splitlines():
            name, kind, raw = line.split()
            profiles[name][version] = (kind, int(raw))

for name, profile in sorted(profiles.items()):
    for kind, raw in set(profile.values()):
        releases = tuple(v for v in versions if profile.get(v) == (kind, raw))
        groups[kind, raw, releases].append(name)
root = Path(__file__).resolve().parents[1] / "src/runtime_data"
with (root / "zone-ids.txt").open("w") as data:
    for (kind, raw, releases), names in sorted(groups.items(), reverse=True):
        print(kind, raw, ",".join(map(str, releases)), *names, file=data)
