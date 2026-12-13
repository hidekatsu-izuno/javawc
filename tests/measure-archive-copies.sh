#!/usr/bin/env bash
# Compare the peak RSS of one dependency and six byte-identical copies.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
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
