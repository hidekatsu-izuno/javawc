"""Extract OpenJDK locale aliases from src.zip or a language subtag registry."""
import argparse
from pathlib import Path
import re
import zipfile


def from_archive(archive):
    with zipfile.ZipFile(archive) as source:
        data = source.read("java.base/sun/util/locale/LocaleEquivalentMaps.java").decode()
    rows = {}
    for line in data.splitlines():
        if ".put(" in line:
            key, *values = re.findall('"([^"]+)"', line)
            if not values or key in rows:
                raise ValueError(f"unexpected map entry: {line}")
            rows[key] = " ".join(values)
    return rows


def from_registry(path, major):
    # Follow EquivMapsGenerator's group order. Reverse mappings must retain
    # the order of aliases in the registry, including chained preferred tags.
    groups = {}
    for record in path.read_text(encoding="utf-8").lower().split("%%"):
        fields = dict(line.split(": ", 1) for line in record.splitlines() if ": " in line)
        if "preferred-value" not in fields:
            continue
        preferred = fields["preferred-value"]
        tag = fields.get("tag") or fields["subtag"]
        kind = fields["type"]
        if kind == "extlang":
            if major == 8:
                continue
            if "prefix" in fields:
                tag = fields["prefix"] + "-" + tag
        if kind in ("region", "variant"):
            preferred, tag = "-" + preferred, "-" + tag
        if major != 8 and preferred not in groups:
            parents = [values for values in groups.values() if preferred in values]
            if parents:
                for values in parents:
                    values.append(tag)
                continue
        groups.setdefault(preferred, []).append(tag)

    rows = {}
    for preferred, aliases in sorted(groups.items()):
        names = [preferred, *aliases]
        if major != 8:
            names = list(dict.fromkeys(names))
        for i, name in enumerate(names):
            if name in rows or len(names) < 2:
                raise ValueError(f"unexpected alias group: {names}")
            rows[name] = " ".join(names[:i] + names[i + 1:])
    return rows


def save(major, rows):
    if major not in (8, 11, 17, 21, 25):
        raise ValueError(f"unsupported OpenJDK release: {major}")
    if rows.get("iw") != "he" or rows.get("-de") != "-dd":
        raise ValueError("incomplete locale data")
    root = Path(__file__).resolve().parents[1] / "src/runtime_data"
    output = root / f"locale-equivalents-{major}.txt"
    data = "".join(f"{key} {rows[key]}\n" for key in sorted(rows)).encode("ascii")
    if major in (11, 17):
        shared = root / "locale-equivalents-25.txt"
        if data != shared.read_bytes():
            raise ValueError(f"JDK {major} requires a separate table from JDK 25")
        print(f"JDK {major} shares all {len(rows)} entries with JDK 25")
    else:
        output.write_bytes(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", type=Path, nargs="*", help="OpenJDK 21 or 25 lib/src.zip")
    parser.add_argument("--registry", nargs=2, action="append", metavar=("MAJOR", "FILE"))
    args = parser.parse_args()
    if not args.archives and not args.registry:
        parser.error("specify src.zip or --registry MAJOR FILE")
    for archive in args.archives:
        version = archive.resolve().parents[1].joinpath("release").read_text()
        major = int(re.search(r'JAVA_VERSION="(?:1\.)?(\d+)', version)[1])
        save(major, from_archive(archive))
    for major, path in args.registry or []:
        save(int(major), from_registry(Path(path), int(major)))


if __name__ == "__main__":
    main()
