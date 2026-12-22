#!/usr/bin/env bash
# javac sees these edges at compile time only. The program grants them at runtime.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/src/app/main" "$work/src/lib"/{api,internal}
echo 'module app { requires lib; exports main; }' >"$work/src/app/module-info.java"
echo 'module lib { exports api; }' >"$work/src/lib/module-info.java"
cat >"$work/src/lib/api/Control.java" <<'JAVA'
package api;
public class Control {
    public static void define(byte[] bytes) throws Exception {
        try {
            Class<?> c = java.lang.invoke.MethodHandles.lookup().defineClass(bytes);
            System.out.println(c.getName() + " in " + c.getModule().getName());
        } catch (IllegalAccessError e) {
            System.out.println(e.getMessage());
        }
    }
    public static void read(Module m) { Control.class.getModule().addReads(m); }
    public static void grant(Module m) { Control.class.getModule().addExports("internal", m); }
}
JAVA
echo 'package internal; public class Base { static { System.out.println("init base"); } }' >"$work/src/lib/internal/Base.java"
echo 'package internal; public interface Hidden {}' >"$work/src/lib/internal/Hidden.java"
echo 'package api; public class Reverse extends main.Exported {}' >"$work/src/lib/api/Reverse.java"
echo 'package api; public class Dynamic extends main.Exported {}' >"$work/src/lib/api/Dynamic.java"
echo 'package main; public class Detached implements internal.Hidden {}' >"$work/src/app/main/Detached.java"
echo 'package main; public class Exported {}' >"$work/src/app/main/Exported.java"
cat >"$work/src/app/main/Probe.java" <<'JAVA'
package main;
import api.Control;
class Child extends internal.Base { static { System.out.println("init child"); } }
class Descendant extends Child {}
class Implementation implements internal.Hidden {}
class Later extends internal.Base {}
public class Probe {
    static class Loader extends ClassLoader {
        void define(byte[] bytes) {
            try {
                Class<?> c = defineClass(null, bytes, 0, bytes.length);
                System.out.println(c.getName() + " in own module " + (c.getModule() == getUnnamedModule()));
            } catch (IllegalAccessError e) {
                System.out.println(e.getMessage());
            }
        }
    }
    static byte[] read(String name) throws Exception {
        try (var in = Probe.class.getResourceAsStream(name)) { return in.readAllBytes(); }
    }
    static void load(String name) throws Exception {
        try {
            System.out.println(Class.forName(name, false, Probe.class.getClassLoader()).getName());
        } catch (IllegalAccessError e) {
            System.out.println(e.getMessage());
        }
    }
    static void literal() {
        try { System.out.println(Implementation.class.getName()); }
        catch (IllegalAccessError e) { System.out.println(e.getMessage()); }
    }
    public static void main(String[] args) throws Exception {
        Module app = Probe.class.getModule();
        load("api.Reverse");
        byte[] dynamic = read("/dynamic.bin");
        Control.define(dynamic);
        Control.read(app);
        Control.define(dynamic);
        load("api.Reverse");
        load("main.Child");
        load("main.Descendant");
        literal();
        byte[] detached = read("/detached.bin");
        Loader one = new Loader();
        Loader two = new Loader();
        one.define(detached);
        Control.grant(one.getUnnamedModule());
        one.define(detached);
        two.define(detached);
        Control.grant(app);
        load("main.Child");
        load("main.Descendant");
        load("main.Implementation");
        literal();
        System.out.println(new Later().getClass().getName());
        System.out.println(new Child().getClass().getName());
    }
}
JAVA
javac --release 11 --module-source-path "$work/src" --add-exports lib/internal=app \
    --add-reads lib=app -d "$work/classes" -m app,lib
mv "$work/classes/lib/api/Dynamic.class" "$work/classes/app/dynamic.bin"
mv "$work/classes/app/main/Detached.class" "$work/classes/app/detached.bin"
jar cf "$work/lib.jar" -C "$work/classes/lib" .
jar cfe "$work/app.jar" main.Probe -C "$work/classes/app" .
"$java" --module-path "$work/lib.jar:$work/app.jar" -m app >"$work/expected"
"$cli" wasm --java-version "$release" --module-path "$work/lib.jar" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/app.hidden"
mv "$work/lib.jar" "$work/lib.hidden"
"$cli" run "$work/app.wasm" >"$work/actual" || { cat "$work/actual"; exit 1; }
# The unnamed module identity changes with the VM instance.
for file in expected actual; do
    sed -E 's/unnamed module @0x[0-9a-f]+/unnamed module @0xID/g' "$work/$file" >"$work/$file.normalized"
done
diff -u "$work/expected.normalized" "$work/actual.normalized"
echo "PASS ModuleHierarchy (Java $release)"
