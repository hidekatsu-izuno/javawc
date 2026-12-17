"""Group identical OpenJDK calendar labels across releases and locales."""
from collections import defaultdict
from pathlib import Path
import sys

groups = defaultdict(lambda: defaultdict(list))
prefix = sys.argv[2]
for version in sys.argv[3:]:
    source = Path(sys.argv[1]) / f"{prefix}-{version}.tsv"
    for row in source.read_text(encoding="utf-8").splitlines():
        tags, rules = row.split("\t", 1)
        for tag in tags.split(","):
            groups[rules][tag].append(str(version))

for rules, locales in sorted(groups.items()):
    tags = defaultdict(list)
    for tag, versions in locales.items():
        tags[",".join(versions)].append(tag)
    print(";".join(v + ":" + ",".join(names) for v, names in tags.items()), rules, sep="\t")
