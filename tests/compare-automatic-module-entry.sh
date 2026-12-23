#!/usr/bin/env bash
# Automatic module metadata must survive removal of the original deployment.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/modules"
cat >"$work/Entry.java" <<'JAVA'
package launch;
import java.lang.module.ModuleDescriptor;
public class Entry {
    public static void main(String[] args) throws Exception {
        describe(Entry.class.getModule());
        describe(lib.Tool.class.getModule());
        describe(other.Other.class.getModule());
        try {
            lib.Tool.fail();
        } catch (IllegalStateException e) {
            for (StackTraceElement frame : e.getStackTrace()) {
                System.out.println(frame.getClassLoaderName() + " " + frame.getModuleName()
                        + " " + frame.getModuleVersion() + " " + frame);
            }
        }
        try (var in = lib.Tool.class.getModule().getResourceAsStream("lib/marker.txt")) {
            System.out.println(new String(in.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8));
        }
    }
    private static void describe(Module module) {
        ModuleDescriptor d = module.getDescriptor();
        System.out.println(d.name() + " " + d.isAutomatic());
        System.out.println(d.mainClass());
        System.out.println(d.rawVersion());
        System.out.println(d.version());
        System.out.println(d.toNameAndVersion());
        System.out.println(d.exports().size());
        System.out.println(module.isExported(module.getPackages().iterator().next()));
    }
}
JAVA
cat >"$work/Tool.java" <<'JAVA'
package lib;
public class Tool {
    public static void main(String[] args) {}
    public static void fail() {
        other.Other.fail();
    }
}
JAVA
cat >"$work/Other.java" <<'JAVA'
package other;
public class Other {
    public static void fail() {
        throw new IllegalStateException("tool failure");
    }
}
JAVA
javac --release 11 -d "$work/classes" "$work"/*.java
printf 'Automatic-Module-Name: app.probe\nMain-Class: launch.Entry\n' >"$work/manifest"
app="$work/probe-1.2.3-beta.jar"
jar cfm "$app" "$work/manifest" -C "$work/classes" launch
printf 'module-resource-80431' >"$work/classes/lib/marker.txt"
jar cfe "$work/modules/tool-kit-2.1.jar" lib.Tool -C "$work/classes" lib
jar cfe "$work/modules/other.jar" absent.Unknown -C "$work/classes" other
"$java" --module-path "$app:$work/modules" -m app.probe >"$work/ref"
"$cli" wasm --java-version "$version" --module-path "$work/modules" "$app" -o "$work/app.wasm"
"$cli" wasm --java-version "$version" --module-path "$work/modules" "$app" -o "$work/split.wasm" \
    --split-jar tools=tool-kit-2.1.jar --split-jar other.jar --split-report "$work/report.json"
python3 - "$work" <<'PY'
import json, pathlib, sys
root = pathlib.Path(sys.argv[1])
parts = json.loads((root / "report.json").read_text())["modules"]
assert {p["name"] for p in parts} == {"tools", "other"}, parts
assert all(p["functions"] > 0 for p in parts), parts
marker = b"module-resource-80431"
assert marker in (root / "split.libs/tools.wasm").read_bytes()
assert marker not in (root / "split.libs/other.wasm").read_bytes()
assert marker not in (root / "split.wasm").read_bytes()
PY
mv "$app" "$work/hidden"
mv "$work/modules" "$work/dependencies"
for image in app split; do
    "$cli" run --allow-dir "" "$work/$image.wasm" >"$work/actual"
    diff -u "$work/ref" "$work/actual"
    echo "PASS automatic module descriptors ($image, Java $version)"
done
