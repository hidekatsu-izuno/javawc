#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=target/debug/javawc-cli
javac --release 25 -d "$work/probe" tests/fixtures/CodeOptionsProbe.java
jar cfe "$work/probe.jar" CodeOptionsProbe -C "$work/probe" .
java -jar "$work/probe.jar" > "$work/ref"
"$cli" run --java-version 25 "$work/probe.jar" > "$work/guest"
mkdir "$work/ref-classes" "$work/app"
python3 - "$work" <<'PY'
from pathlib import Path
import json, sys
root = Path(sys.argv[1])
ref, guest = [(root / name).read_text().splitlines() for name in ('ref', 'guest')]
def get(rows, mode):
    prefix = f'labels {mode} '
    raw, = [row[len(prefix):] for row in rows if row.startswith(prefix)]
    return bytes(n & 255 for n in json.loads(raw))
# OpenJDK 25 may retain the original exception_table_length when one
# of two handlers is dropped. Check every byte against the live-only
# control and allow only that exact reference discrepancy.
expected = get(ref, 4)
for name, rows in [('ref-classes', ref), ('app', guest)]:
    data = get(rows, 2)
    (root / name / 'Ranges.class').write_bytes(data)
    if name == 'app' and data != expected:
        raise SystemExit('Guest mixed handler table differs from live-only control')
    if name == 'ref-classes' and data != expected:
        code = bytes.fromhex('04 1a 6c ac 57 02 ac')
        offset = expected.index(code) + len(code)
        if expected[offset:offset+2] != b'\x00\x01' or data != expected[:offset]+b'\x00\x02'+expected[offset+2:]:
            raise SystemExit('Unexpected OpenJDK mixed handler difference')
        (root / 'bad-count').touch()
for n, (a, b) in enumerate(zip(ref, guest, strict=True), 1):
    if a != b and not a.startswith('labels 2 '):
        raise SystemExit(f'Option mismatch on line {n}\n{a}\n{b}')
PY
cat > "$work/RunRanges.java" <<'JAVA'
public class RunRanges {
    public static void main(String[] args) {
        if (Ranges.read(1) != 1 || Ranges.read(0) != -1) throw new AssertionError();
        System.out.println("PASS RunRanges");
    }
}
JAVA
javac --release 25 -cp "$work/app" -d "$work/app" "$work/RunRanges.java"
if [[ -e "$work/bad-count" ]]; then
    if java -Xverify:all -cp "$work/ref-classes:$work/app" RunRanges >"$work/check" 2>&1; then
        echo 'Unexpectedly accepted invalid exception count' >&2
        exit 1
    fi
    grep -q 'ClassFormatError' "$work/check"
    echo "Confirmed OpenJDK rejected its mixed-handler class with ClassFormatError"
fi
jar cfe "$work/app.jar" RunRanges -C "$work/app" .
java -Xverify:all -jar "$work/app.jar" > "$work/jvm"
"$cli" run --java-version 25 "$work/app.jar" > "$work/wasm"
diff -u "$work/jvm" "$work/wasm"
echo "PASS CodeOptionsProbe"
cat "$work/jvm"
