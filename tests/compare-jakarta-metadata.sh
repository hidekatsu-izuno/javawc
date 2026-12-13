#!/usr/bin/env bash
# Compile with both namespaces but ship only the Jakarta definition.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{old,modern,reference,app}
cat >"$work/old/Widget.java" <<'JAVA'
package javax.example.extension;

public class Widget {
    public enum Kind { DEFAULT, CUSTOM }
    @java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)
    public @interface Binding {
        Class<?> type();
        Kind kind();
        Class<?>[] alternatives();
        String label();
    }
    public Widget identity() { return this; }
}
JAVA
sed 's/^package javax/package jakarta/' "$work/old/Widget.java" >"$work/modern/Widget.java"
for dir in old modern; do
    javac --release 8 -d "$work/$dir" "$work/$dir/Widget.java"
done
# A primitive descriptor letter before Ljavax inside a package is part of the name.
echo 'package app.ILjavax.servlet; public class Marker {}' >"$work/modern/Marker.java"
javac --release 8 -d "$work/modern" "$work/modern/Marker.java"
cat >"$work/app/Metadata.java" <<'JAVA'
import javax.example.extension.Widget;
import java.util.function.Function;
import java.lang.invoke.MethodType;

@Widget.Binding(type = Widget.class, kind = Widget.Kind.CUSTOM,
    alternatives = {Widget[][].class, jakarta.example.extension.Widget.class},
    label = "javax.example.extension.Widget")
public class Metadata {
    static Class<?> check(app.ILjavax.servlet.Marker marker, int i, long l, boolean b, Widget widget) {
        return marker.getClass();
    }

    public static void main(String[] args) throws Exception {
        jakarta.example.extension.Widget.Binding binding =
            Metadata.class.getAnnotation(jakarta.example.extension.Widget.Binding.class);
        System.out.println(binding.type() == jakarta.example.extension.Widget.class);
        System.out.println(binding.kind() == jakarta.example.extension.Widget.Kind.CUSTOM);
        System.out.println(binding.alternatives()[0] == jakarta.example.extension.Widget[][].class);
        System.out.println(binding.alternatives()[1] == Widget.class);
        System.out.println(binding.label());
        Function<Widget, Widget> fn = Widget::identity;
        Object instance = new jakarta.example.extension.Widget();
        System.out.println(fn.apply((Widget) instance) == instance);
        System.out.println(check(new app.ILjavax.servlet.Marker(), 1, 2L, true, new Widget()).getName());
        String item = "L" + args[0].replace('.', '/') + ";";
        MethodType type = MethodType.fromMethodDescriptorString(
            "([[" + item + ")" + item, Metadata.class.getClassLoader());
        System.out.println(type.parameterType(0) == jakarta.example.extension.Widget[][].class);
        System.out.println(type.returnType() == jakarta.example.extension.Widget.class);
        System.out.println(type.toMethodDescriptorString());
        System.out.println(Class.forName("[[L" + args[0] + ";") == jakarta.example.extension.Widget[][].class);
    }
}
JAVA
sed 's/^import javax/import jakarta/' "$work/app/Metadata.java" >"$work/reference/Metadata.java"
javac --release 8 -cp "$work/modern" -d "$work/reference" "$work/reference/Metadata.java"
javac --release 8 -cp "$work/old:$work/modern" -d "$work/app" "$work/app/Metadata.java"
java -cp "$work/reference:$work/modern" Metadata jakarta.example.extension.Widget >"$work/expected"
jar cfe "$work/app.jar" Metadata -C "$work/app" Metadata.class -C "$work/modern" jakarta -C "$work/modern" app
for release in 8 11 17 21 25; do
    "$cli" run --java-version "$release" "$work/app.jar" -- javax.example.extension.Widget >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS Jakarta metadata and method reference (Java $release)"
done
