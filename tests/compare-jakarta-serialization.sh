#!/usr/bin/env bash
# Read an OpenJDK stream containing legacy binary names with only Jakarta classes deployed.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
legacy="$repo/javax/inject/javax.inject/1/javax.inject-1.jar"
modern="$repo/jakarta/inject/jakarta.inject-api/2.0.1/jakarta.inject-api-2.0.1.jar"
mkdir "$work/modern"
cat >"$work/Widget.java" <<'JAVA'
package javax.example.extension;
public class Widget implements java.io.Serializable {
    private static final long serialVersionUID = 42L;
    public String text = "javax.example.extension.Widget";
}
JAVA
cat >"$work/StreamProbe.java" <<'JAVA'
import java.io.*;
import javax.example.extension.Widget;
import javax.inject.Provider;
public class StreamProbe {
    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                Widget widget = new Widget();
                out.writeObject(widget);
                out.writeObject(new Widget[][] {{widget}});
                out.writeObject(Widget.class);
                out.writeObject(Widget[][].class);
                out.writeObject(Provider.class);
            }
            return;
        }
        try (ObjectInputStream in = new ObjectInputStream(System.in)) {
            Widget first = (Widget) in.readObject();
            System.out.println(first.text);
            Widget[][] grid = (Widget[][]) in.readObject();
            System.out.println(grid[0][0] == first);
            System.out.println(in.readObject() == Widget.class);
            System.out.println(in.readObject() == Widget[][].class);
            System.out.println(in.readObject() == Provider.class);
        } catch (ClassNotFoundException missing) {
            System.out.println("missing");
        }
    }
}
JAVA
javac --release 11 -cp "$legacy" -d "$work/old" "$work/"*.java
java -cp "$work/old:$legacy" StreamProbe write >"$work/data"
java -cp "$work/old:$legacy" StreamProbe <"$work/data" >"$work/expected"
sed 's/^package javax/package jakarta/' "$work/Widget.java" >"$work/modern/Widget.java"
sed 's/^import javax/import jakarta/' "$work/StreamProbe.java" >"$work/modern/StreamProbe.java"
javac --release 11 -cp "$modern" -d "$work/modern" "$work/modern/"*.java
jar cfe "$work/app.jar" StreamProbe -C "$work/modern" StreamProbe.class -C "$work/modern" jakarta
"$cli" run "$work/app.jar" <"$work/data" >"$work/on"
diff -u "$work/expected" "$work/on"
java -cp "$work/app.jar:$modern" StreamProbe <"$work/data" >"$work/expected"
"$cli" run --disable-javax-to-jakarta "$work/app.jar" <"$work/data" >"$work/off"
diff -u "$work/expected" "$work/off"
echo 'PASS Jakarta serialization (legacy object, arrays, shared handles and class tokens, on/off)'
