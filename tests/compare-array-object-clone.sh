#!/usr/bin/env bash
# Some compilers use invokevirtual Object.clone even for array receivers.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes"
cat >"$work/ArrayObjectClone.java" <<'JAVA'
public class ArrayObjectClone {
    static int[] copy(int[] a) { return a.clone(); }
    public static void main(String[] args) {
        int[] a = {3, 4};
        int[] b = copy(a);
        b[0] = 9;
        System.out.println(a[0] + ":" + b[0] + ":" + b[1]);
        Object[] x = new String[]{"value"};
        Object[] y = x.clone();
        System.out.println(x != y && y instanceof String[] && x[0] == y[0]);
        try {
            copy(null);
            throw new AssertionError("missing NullPointerException");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
JAVA
javac --release 8 -Xlint:-options -d "$work/classes" "$work/ArrayObjectClone.java"
python3 - "$work/classes/ArrayObjectClone.class" <<'PY'
from pathlib import Path
import struct, sys
path = Path(sys.argv[1])
data = bytearray(path.read_bytes())
def u2(i):
    return struct.unpack_from(">H", data, i)[0]
cp = {}
pos = 10
for index in range(1, u2(8)):
    tag = data[pos]
    cp[index] = pos
    pos += 1
    if tag == 1:
        pos += 2 + u2(pos)
    else:
        pos += {7: 2, 8: 2, 9: 4, 10: 4, 12: 4}[tag]
def utf8(index):
    p = cp[index] + 1
    return data[p+2:p+2+u2(p)]
obj = next(i for i, p in cp.items()
           if data[p] == 7 and utf8(u2(p+1)) == b"java/lang/Object")
count = 0
for p in cp.values():
    if data[p] == 10 and utf8(u2(cp[u2(p+3)]+1)) == b"clone":
        assert utf8(u2(cp[u2(p+1)]+1)).startswith(b"[")
        struct.pack_into(">H", data, p+1, obj)
        count += 1
assert count == 2
path.write_bytes(data)
PY
jar cfe "$work/app.jar" ArrayObjectClone -C "$work/classes" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ {sub(/^1\./, "", $3); print $3}')
    "$java" -Xverify:all -jar "$work/app.jar" >"$work/reference"
    "$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS Object.clone on arrays (Java $version)"
done
