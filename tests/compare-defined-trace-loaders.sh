#!/usr/bin/env bash
# Define identical bytecode under distinct loader identities in the same store.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Entry.java" <<'JAVA'
public class Entry extends ClassLoader {
    Entry(String name) { super(name, ClassLoader.getSystemClassLoader()); }
    Class<?> load(byte[] bytes) { return defineClass(null, bytes, 0, bytes.length); }
    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (var input = Entry.class.getResourceAsStream("/payload.bin")) {
            bytes = input.readAllBytes();
        }
        var a = new Entry("first").load(bytes).getMethod("capture");
        var b = new Entry(null).load(bytes).getMethod("capture");
        var c = new Entry("別のローダー").load(bytes).getMethod("capture");
        for (var method : new java.lang.reflect.Method[]{a, b, c, a}) {
            Throwable failure = (Throwable) method.invoke(null);
            for (var frame : failure.getStackTrace()) {
                if (frame.getClassName().equals("Payload") || frame.getClassName().equals("Entry")) {
                    System.out.println(frame.getClassLoaderName() + " | " + frame);
                }
            }
        }
    }
}
JAVA
cat >"$work/Payload.java" <<'JAVA'
public class Payload {
    public static Throwable capture() { return new Throwable(); }
}
JAVA
javac --release 11 -d "$work/classes" "$work/Entry.java" "$work/Payload.java"
mv "$work/classes/Payload.class" "$work/classes/payload.bin"
jar cfe "$work/app.jar" Entry -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/ref"
[[ $(wc -l <"$work/ref") == 8 ]]
"$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/hidden"
"$cli" run --allow-dir "" "$work/app.wasm" >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS defined class trace loaders (Java $version)"
