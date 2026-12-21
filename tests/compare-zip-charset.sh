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
# Python's default writer always marks non-ASCII names as UTF-8.
class LegacyEntry(zipfile.ZipInfo):
    def _encodeFilenameFlags(self):
        return self.filename.encode(self.codec), self.flag_bits

for codec, folder, label in [('latin1', 'café', 'été'), ('shift_jis', '資料', '説明')]:
    with zipfile.ZipFile(f'{sys.argv[1]}/{codec}.zip','w') as archive:
        archive.comment = label.encode(codec)
        for path in [folder+'/', folder+'/'+label+'.txt']:
            item = LegacyEntry(path)
            item.codec = codec
            item.comment = label.encode(codec)
            archive.writestr(item, b'X')
        item = zipfile.ZipInfo('星.txt')
        item.comment = '星'.encode()
        archive.writestr(item, b'Y')
PY
javac --release 8 -Xlint:-options -encoding UTF-8 -d "$work/classes" tests/fixtures/ZipCharsetProbe.java
jar cfe "$work/app.jar" ZipCharsetProbe -C "$work/classes" .
"$java" -Dfile.encoding=UTF-8 -jar "$work/app.jar" "$work/data/latin1.zip" "$work/data/shift_jis.zip" >"$work/reference"
"$cli" run --java-version "$version" --allow-dir "$work/data::/data" "$work/app.jar" -- /data/latin1.zip /data/shift_jis.zip >"$work/output"
diff -u "$work/reference" "$work/output"
echo "PASS ZipCharsetProbe (Java $version)"
