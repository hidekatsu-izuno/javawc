#!/usr/bin/env bash
# Compare the peak RSS of one dependency and six byte-identical copies.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
if [[ ${1:-} == --entries ]]; then
    # Isolate per-entry index memory from copying large member bodies.
    python3 - <<'INDEX'
import io, zipfile
data = io.BytesIO()
with zipfile.ZipFile(data, "w") as jar:
    jar.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nMulti-Release: true\r\n\r\n")
    for i in range(5000):
        name = f"com/example/project/entry{i:05}.txt"
        jar.writestr(name, "base")
        if i % 5 == 0:
            jar.writestr("META-INF/versions/17/" + name, "17")
for count in (1, 24):
    with zipfile.ZipFile(f"{count}.war", "w") as war:
        for i in range(count):
            war.writestr(f"WEB-INF/lib/{i:02}.jar", data.getvalue())
with zipfile.ZipFile("large.jar", "w") as jar:
    for i in range(60000):
        jar.writestr(f"org/example/app/Sample{i:06}.xml", "test")
INDEX
    for file in 1.war 24.war large.jar; do
        /usr/bin/time -f "$file %U user s peak RSS %M KiB" "$cli" inspect --resolve-class-path "$file" >report
        if [[ $file == *.war ]]; then
            test "$(grep -c '^Dependency ' report)" = "${file%.war}"
        fi
    done
    exit 0
fi
python3 - <<'PY'
import zipfile, shutil
from pathlib import Path
with zipfile.ZipFile('library.jar', 'w') as lib:
    lib.writestr('data.bin', bytes(16 * 1024**2))
for count in (1, 6):
    paths = [f'copy-{i}.jar' for i in range(count)]
    for name in paths:
        if not Path(name).exists():
            shutil.copyfile('library.jar', name)
    with zipfile.ZipFile(f'plain-{count}.jar', 'w') as app:
        app.writestr('META-INF/MANIFEST.MF', 'Class-Path: ' + ' '.join(paths) + '\n')
    for kind, prefix in [('boot', 'BOOT-INF'), ('war', 'WEB-INF')]:
        ext = 'war' if kind == 'war' else 'jar'
        with zipfile.ZipFile(f'{kind}-{count}.{ext}', 'w') as app:
            app.writestr(prefix + '/classes/', '')
            for name in paths:
                app.write(name, prefix + '/lib/' + name)
PY
for layout in plain boot war; do
    ext=jar
    if [[ $layout == war ]]; then ext=war; fi
    for count in 1 6; do
        /usr/bin/time -f "$layout $count peak RSS %M KiB" "$cli" inspect --resolve-class-path \
            "$layout-$count.$ext" >report
        test "$(grep -c '^Dependency ' report)" = "$count"
    done
done
