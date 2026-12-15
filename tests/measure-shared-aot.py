"""Account for Wasmtime ELF artifacts. Equal bytes do not imply safe sharing."""
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
import re
import subprocess
import sys


def wasm_functions(path):
    # The function section counts locally defined functions. Wasmtime emits
    # one wasm[0]::function[...] symbol per definition, excluding imports.
    data = iter(path.read_bytes())
    assert bytes(next(data) for _ in range(8)) == b"\0asm\1\0\0\0"

    def uleb():
        result = 0
        for shift in range(0, 35, 7):
            byte = next(data)
            result |= (byte & 127) << shift
            if byte < 128:
                return result
        raise ValueError("invalid varuint32")

    for section in data:
        size = uleb()
        if section == 3:
            return uleb()
        for _ in range(size):
            next(data)
    raise ValueError("missing Wasm function section")


def inspect(path):
    data = path.read_bytes()
    sections = subprocess.check_output(["readelf", "-SW", path], text=True)
    sizes = Counter()
    text = None
    for name, address, offset, size in re.findall(
        r"^\s*\[\s*\d+\]\s+(\.\S+)\s+\S+\s+(\w+)\s+(\w+)\s+(\w+)",
        sections, re.MULTILINE
    ):
        sizes[name] = int(size, 16)
        if name == ".text":
            assert int(address, 16) == 0
            start = int(offset, 16)
            text = memoryview(data)[start:start + sizes[name]]
    assert text and len(text) == sizes[".text"]
    sizes["headers+gaps"] = len(data) - sum(sizes.values())
    assert sizes["headers+gaps"] >= 0

    bodies = Counter()
    symbols = subprocess.check_output(["nm", "-nS", path], text=True)
    end = 0
    for line in symbols.splitlines():
        addr, size, kind, name = line.split(maxsplit=3)
        if kind.lower() != "t":
            continue
        addr, size = int(addr, 16), int(size, 16)
        assert end <= addr and addr + size <= len(text)
        end = addr + size
        if "::function[" in name:
            group = "wasm"
        elif "trampoline" in name:
            group = "trampoline"
        elif name.startswith("module_start"):
            group = "start"
        else:
            group = "other"
        bodies[group, size, sha256(text[addr:end]).digest()] += 1
    assert bodies
    return sizes, bodies


def report(directory):
    paths = sorted(directory.glob("*.cwasm"))
    assert paths, f"no AOT artifacts in {directory}"
    main_count = wasm_functions(directory.with_suffix(".wasm"))
    main_sizes = []
    total = Counter()
    locations = defaultdict(list)
    extras = defaultdict(list)
    for path in paths:
        sizes, bodies = inspect(path)
        functions = sum(n for (kind, _, _), n in bodies.items() if kind == "wasm")
        if functions == main_count:
            main_sizes.append(sum(sizes.values()))
        print(path.stem[:12], "functions", functions, "file", sum(sizes.values()), "text", sizes[".text"],
              "symbols", sum(bodies.values()))
        total.update(sizes)
        for key, count in bodies.items():
            locations[key].append(count)
            if functions != main_count:
                extras[key].append(count)
    print("files", len(paths), "bytes", sum(total.values()))
    assert len(main_sizes) == 1, (main_count, main_sizes)
    print("main", main_sizes[0], "extra modules", sum(total.values()) - main_sizes[0])
    print("sections", dict(total))
    code = Counter()
    duplicates = Counter()
    overlap = Counter()
    for (group, size, _), counts in locations.items():
        code[group] += sum(counts) * size
        # Keep every copy in the module with the most occurrences. This
        # excludes repeats confined to a single module from the estimate.
        if len(counts) > 1:
            extra = (sum(counts) - max(counts)) * size
            duplicates[group] += extra
            overlap[len(counts)] += extra
    print("symbol bytes", dict(code), "padding/unnamed", total[".text"] - sum(code.values()))
    print("cross-module equal bytes beyond retained copies", dict(duplicates))
    print("by number of modules", dict(sorted(overlap.items())))
    extra_only = Counter()
    for (group, size, _), counts in extras.items():
        if len(counts) > 1:
            extra_only[group] += (sum(counts) - max(counts)) * size
    print("equal bytes among extra modules only", dict(extra_only))
    return total, {path.name for path in paths}


if __name__ == "__main__":
    base = None
    for arg in sys.argv[1:]:
        print(arg)
        sizes, files = report(Path(arg))
        if base is None:
            base, initial = sizes, files
        else:
            print("delta", sum(sizes.values()) - sum(base.values()),
                  "text delta", sizes[".text"] - base[".text"],
                  "common keys", len(initial & files))
