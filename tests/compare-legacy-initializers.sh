#!/usr/bin/env bash
# A pre-51 class initializer is implicitly static. Java 8 also accepts
# declarations that do not qualify as class initializers in newer bytecode.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Legacy.java" <<'JAVA'
public class Legacy {
    static int value;
    static { value = 42; }
    public static void main(String[] args) { System.out.println(value); }
}
JAVA
javac --release 8 -Xlint:-options -g:none -d "$work" "$work/Legacy.java"
# Locate the method by the indices emitted by javac, independent of pool order.
javap -v "$work/Legacy.class" >"$work/constants"
python3 - "$work" <<'PY'
from pathlib import Path
import re, struct, sys
root = Path(sys.argv[1])
data = (root / "Legacy.class").read_bytes()
names = {s: int(i) for i, s in re.findall(r'#(\d+) = Utf8\s+(\S+)', (root / "constants").read_text())}
header = struct.pack(">5H", 8, names["<clinit>"], names["()V"], 1, names["Code"])
assert data.count(header) == 1
pos = data.index(header)
for major in (50, 52):
    for variant in ("implicit", "parameter"):
        output = bytearray(data)
        struct.pack_into(">H", output, 6, major)
        if variant == "implicit":
            struct.pack_into(">H", output, pos, 0)
        else:
            struct.pack_into(">H", output, pos + 4, names["(I)V"])
        # A receiver or int parameter occupies a local variable slot.
        struct.pack_into(">H", output, pos + len(header) + 6, 1)
        path = root / f"{major}-{variant}"
        path.mkdir()
        (path / "Legacy.class").write_bytes(output)
PY
for major in 50 52; do
    if [[ $major == 52 && $version != 8 ]]; then continue; fi
    for variant in implicit parameter; do
        jar cfe "$work/app.jar" Legacy -C "$work/$major-$variant" .
        "$java" -jar "$work/app.jar" >"$work/ref"
        "$cli" run --java-version "$version" "$work/app.jar" >"$work/out"
        diff -u "$work/ref" "$work/out"
        echo "PASS Legacy (Java $version, class $major, $variant)"
    done
done
