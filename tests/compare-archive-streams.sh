#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/data"
python3 - "$work/data" <<'PY'
import sys, zipfile
for name, flag in [('mr', 'true'), ('plain','false')]:
    with zipfile.ZipFile(f'{sys.argv[1]}/{name}.jar','w',zipfile.ZIP_DEFLATED) as jar:
        jar.writestr('META-INF/MANIFEST.MF', f'Manifest-Version: 1.0\r\nMulti-Release: {flag}\r\n\r\n')
        jar.writestr('META-INF/versions/17/test.txt', bytes([17]))
        jar.writestr('META-INF/versions/8/fallback.txt', b'V')
        jar.writestr('dir/', '')
        jar.writestr('dir/名前.txt', 'unicode')
        jar.writestr('test.txt', bytes([8]))
        jar.writestr('META-INF/versions/', '')
        jar.writestr('META-INF/versions/11/', '')
        jar.writestr('META-INF/versions/11/only.txt', 'only')
        jar.writestr('META-INF/versions/11/test.txt', bytes([11]))
        jar.writestr('META-INF/versions/21/test.txt', bytes([21]))
        jar.writestr('META-INF/versions/25/test.txt', bytes([25]))
        jar.writestr('META-INF/versions/26/future.txt', 'future')
        jar.writestr('META-INF/versions/bad/key.txt', 'malformed')
        jar.writestr('META-INF/versions/11/META-INF/hidden.txt', 'hidden')
        jar.writestr('fallback.txt', b'B')
        jar.writestr('end', 'end')
PY
compare_stream() {
    local name=$1 release=$2
    javac --release "$release" -Xlint:-options -encoding UTF-8 -d "$work/$name" "tests/fixtures/$name.java"
    jar cfe "$work/app.jar" "$name" -C "$work/$name" .
    "$java" -Dfile.encoding=UTF-8 -jar "$work/app.jar" "$work/data/mr.jar" "$work/data/plain.jar" >"$work/reference"
    "$cli" run --java-version "$version" --allow-dir "$work/data::/data" "$work/app.jar" -- /data/mr.jar /data/plain.jar >"$work/output"
    diff -u "$work/reference" "$work/output"
    echo "PASS $name (Java $version)"
}
compare_stream ArchiveStreamProbe 8
if (( version >= 11 )); then compare_stream VersionedStreamProbe 11; fi
