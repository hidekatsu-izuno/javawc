#!/usr/bin/env python3
"""Refresh package counts in COMPATIBILITY.md, preserving runtime notes."""
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess

ROOT = Path(__file__).resolve().parents[1]
BEGIN = "<!-- api-support:start -->"
END = "<!-- api-support:end -->"


def inventories():
    # Both reports must describe the same build, even while sources are changing.
    # Java SE writes module directories and Jakarta writes the jakarta/ package.
    with TemporaryDirectory() as classes:
        env = dict(os.environ, JAVAWC_API_OUTPUT=classes)
        subprocess.run(
            ["cargo", "test", "--locked", "--lib", "--", "--ignored",
             "export_java_se_declarations", "export_jakarta_declarations"],
            cwd=ROOT, env=env, check=True,
        )
        return compare(classes)


def compare(classes):
    env = dict(os.environ, JAVAWC_API_CLASSES=classes)

    def inventory(script, *args):
        return subprocess.check_output(
            ["bash", f"tests/{script}.sh", *args], cwd=ROOT, env=env, text=True,
        )

    return inventory("compare-java-se"), inventory("compare-jakarta-api", "--packages")


def counts(report):
    rows = {}
    modules = {}
    module = None
    package_table = False
    for line in report.splitlines():
        if line.startswith("## "):
            module = line[3:].strip()
        if line.startswith("| Package |"):
            package_table = True
        elif not line.startswith("|"):
            package_table = False
        elif package_table and not line.startswith("|---"):
            name, *cells = (cell.strip() for cell in line.strip("|").split("|"))
            if name in rows or len(cells) != 3:
                raise ValueError(f"Unexpected inventory row: {line}")
            values = tuple(tuple(map(int, cell.split("/"))) for cell in cells)
            if any(len(pair) != 2 or not 0 <= pair[0] <= pair[1] for pair in values):
                raise ValueError(f"Invalid declaration counts: {line}")
            rows[name] = values
            if module:
                modules[name] = module
    if not rows:
        raise ValueError("No package counts in report")
    return rows, modules


def render(document, java, jakarta):
    se, modules = counts(java)
    jakarta, _ = counts(jakarta)
    if modules.keys() != se.keys():
        raise ValueError("Missing module for a Java SE package")
    version = next(line for line in java.splitlines() if line.startswith("Generated with OpenJDK "))

    before, original = document.split(BEGIN)
    old, after = original.split(END)
    notes = {}
    module_column = False
    for line in old.splitlines():
        if line.startswith("| Module |"):
            module_column = True
        elif line.startswith("| Package |"):
            module_column = False
        if line.startswith("| `"):
            if module_column:
                line = line.split("|", 2)[2]
            label, _, _, _, note = line.strip("|").split("|", 4)
            package = label.strip().strip("`")
            if package in notes:
                raise ValueError(f"Duplicate package: {package}")
            notes[package] = note.strip()
    if se.keys() & jakarta.keys():
        raise ValueError("Multiple inventories for the same package")
    packages = {**se, **jakarta}
    lost = [pkg for pkg, note in notes.items() if note and pkg not in packages]
    if lost:
        raise ValueError(f"Check notes before removing packages: {lost}")

    def row(label, values, note, module=None):
        cells = [f"{n:,}/{total:,}" if total else "—" for n, total in values]
        prefix = [] if module is None else [module]
        return "| " + " | ".join([*prefix, label, *cells, note]) + " |"

    lines = []
    for heading, label, group in [("Java SE packages", "Java SE 25", se),
                                  ("Jakarta packages", "Jakarta", jakarta)]:
        lines += [f"### {heading}", ""]
        header = ["| Package | Types | Methods + constructors | Fields | Runtime notes |",
                  "|---|---:|---:|---:|---|"]
        if group is se:
            lines += [version, ""]
            header = ["| Module " + header[0], "|---" + header[1]]
        lines += header
        totals = []
        for column in zip(*group.values()):
            matched, reference = zip(*column)
            totals.append((sum(matched), sum(reference)))
        covered = sum(values[0][0] > 0 for values in group.values())
        summary = f"{covered}/{len(group)} packages have at least one matching type."
        lines.append(row(f"**{label} total**", totals, summary, "" if group is se else None))
        missing = []
        for pkg, values in sorted(group.items()):
            target = lines if any(n for n, _ in values) else missing
            module = f"`{modules[pkg]}`" if group is se else None
            target.append(row(f"`{pkg}`", values, notes.get(pkg, ""), module))
        if missing:
            lines += ["", "<details>", f"<summary>Packages with no matching declarations ({len(missing)})</summary>",
                      "", *header, *missing, "", "</details>"]
        lines.append("")
    return before + BEGIN + "\n\n" + "\n".join(lines) + "\n" + END + after


if __name__ == "__main__":
    java, jakarta = inventories()
    document = ROOT / "docs/COMPATIBILITY.md"
    document.write_text(render(document.read_text(), java, jakarta))
