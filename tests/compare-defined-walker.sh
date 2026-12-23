#!/usr/bin/env bash
# Class identity must survive both getCallerClass and an escaped StackFrame.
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
        var a = new Entry("first").load(bytes);
        var b = new Entry("second").load(bytes);
        var frames = new StackWalker.StackFrame[3];
        int index = 0;
        for (Class<?> type : new Class<?>[]{a, b, a}) {
            Object result = type.getMethod("capture").invoke(null);
            System.out.println(type.getClassLoader().getName() + " " + (result == type));
            frames[index++] = (StackWalker.StackFrame) type.getMethod("snapshot").invoke(null);
        }
        // Resolve descriptors only after all walks have closed and the
        // second loader has defined a class with the same binary name.
        for (int i = 0; i < frames.length; i++) {
            var frame = frames[i];
            var owner = i == 1 ? b : a;
            var signature = frame.getMethodType();
            System.out.println(frame.getDescriptor() + " " +
                (frame.getDeclaringClass() == owner && signature.parameterType(0) == owner));
        }
    }
}
JAVA
cat >"$work/Payload.java" <<'JAVA'
public class Payload {
    public static Class<?> capture() {
        return caller();
    }
    static Class<?> caller() {
        return StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE).getCallerClass();
    }
    public static StackWalker.StackFrame snapshot() {
        return frame(null);
    }
    static StackWalker.StackFrame frame(Payload unused) {
        return StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE)
            .walk(frames -> frames.findFirst().get());
    }
}
JAVA
javac --release 11 -d "$work/classes" "$work/Entry.java" "$work/Payload.java"
mv "$work/classes/Payload.class" "$work/classes/payload.bin"
jar cfe "$work/app.jar" Entry -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/ref"
[[ $(grep -c ' true$' "$work/ref") == 6 ]]
[[ $(grep -Fxc '(LPayload;)Ljava/lang/StackWalker$StackFrame; true' "$work/ref") == 3 ]]
"$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
mv "$work/app.jar" "$work/hidden"
"$cli" run --allow-dir "" "$work/app.wasm" >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS defined StackWalker (Java $version)"
