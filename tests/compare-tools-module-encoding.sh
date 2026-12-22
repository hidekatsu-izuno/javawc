#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/ref"/{manager,option,command,invalid}
python3 - "$work/ref" <<'PY'
from pathlib import Path
import sys
sources = {
    'example.api/module-info.java': 'module example.api { exports api; }',
    'example.api/api/Value.java': "package api; public class Value { public static int base() { return 'é'; } }",
    'example.app/module-info.java': 'module example.app { requires example.api; exports app; }',
    'example.app/app/Answer.java': "package app; public class Answer { public static int value() { return api.Value.base() + 'ü'; } }",
}
for encoding in ('ISO-8859-1', 'UTF-16LE'):
    for path, text in sources.items():
        file = Path(sys.argv[1], encoding, path)
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding=encoding)
import shutil
bad = Path(sys.argv[1], 'broken')
shutil.copytree(Path(sys.argv[1], 'ISO-8859-1'), bad)
(bad / 'example.api/api/Value.java').write_bytes(
    "package api;\r\npublic class Value { // café\r\n\tpublic static int base() { return missing; }\r\n}".encode('ISO-8859-1'))
PY
cp -r "$work/ref" "$work/guest"
javac --release 25 -d "$work/classes" tests/fixtures/ToolsModuleEncodingProbe.java
jar cfe "$work/app.jar" ToolsModuleEncodingProbe -C "$work/classes" .
java -jar "$work/app.jar" "$work/ref" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/guest::/work" "$work/app.jar" -- /work >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'public class Invoke { public static void main(String[] args) { System.out.println(app.Answer.value()); } }' >"$work/Invoke.java"
javac --release 25 --module-path "$work/ref/manager" --add-modules example.app -d "$work/runner" "$work/Invoke.java"
for mode in manager option command; do
    java --module-path "$work/ref/$mode" --add-modules example.app -cp "$work/runner" Invoke >"$work/expected"
    java --module-path "$work/guest/$mode" --add-modules example.app -cp "$work/runner" Invoke >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    grep -Fxq 485 "$work/actual"
done
echo 'PASS ToolsModuleEncodingProbe'
