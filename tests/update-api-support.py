#!/usr/bin/env python3
"""Refresh the Java SE inventory and compatibility package counts, preserving runtime notes."""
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
    package_table = False
    for line in report.splitlines():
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
    if not rows:
        raise ValueError("No package counts in report")
    return rows


def render(document, se, jakarta):
    before, original = document.split(BEGIN)
    old, after = original.split(END)
    notes = {}
    for line in old.splitlines():
        if line.startswith("| `"):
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

    def row(label, values, note):
        cells = [f"{n:,}/{total:,}" if total else "—" for n, total in values]
        return "| " + " | ".join([label, *cells, note]) + " |"

    header = ["| Package | Types | Methods + constructors | Fields | Runtime notes |",
              "|---|---:|---:|---:|---|"]
    lines = header.copy()
    for label, group in [("Java SE 25", se), ("Jakarta", jakarta)]:
        totals = []
        for column in zip(*group.values()):
            matched, reference = zip(*column)
            totals.append((sum(matched), sum(reference)))
        covered = sum(values[0][0] > 0 for values in group.values())
        summary = f"{covered}/{len(group)} packages have at least one matching type."
        lines.append(row(f"**{label} total**", totals, summary))
    missing = []
    for pkg, values in sorted(packages.items()):
        target = lines if any(n for n, _ in values) else missing
        target.append(row(f"`{pkg}`", values, notes.get(pkg, "")))
    if missing:
        lines += ["", "<details>", f"<summary>Packages with no matching declarations ({len(missing)})</summary>",
                  "", *header, *missing, "", "</details>"]
    return before + BEGIN + "\n\n" + "\n".join(lines) + "\n\n" + END + after


if __name__ == "__main__":
    java, jakarta = inventories()
    document = ROOT / "docs/COMPATIBILITY.md"
    updated = render(document.read_text(), counts(java), counts(jakarta))
    (ROOT / "docs/JAVA_SE_25.md").write_text(java)
    document.write_text(updated)
