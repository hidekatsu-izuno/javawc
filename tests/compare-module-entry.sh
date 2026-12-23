#!/usr/bin/env bash
# Give the module descriptor and the outer manifest different launch classes.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/modules"
echo 'module probe {}' >"$work/module-info.java"
cat >"$work/Entry.java" <<'JAVA'
package launch;
class Entry {
    public static void main(String[] args) {
        System.out.println("descriptor");
        for (String name : new String[]{"jdk.module.main", "jdk.module.main.class",
                "sun.java.command", "java.class.path"}) {
            System.out.println(name + "=" + System.getProperty(name));
        }
        System.out.println(Entry.class.getModule().getName());
        System.out.println(Entry.class.getModule().getDescriptor().mainClass());
        System.out.println(new Throwable().getStackTrace()[0]);
        System.out.println(new StackTraceElement("custom", "manual", "2.0",
                "launch.Entry", "main", "Entry.java", 7));
        System.setProperties(null);
        System.out.println("reset module=" + System.getProperty("jdk.module.main"));
        System.out.println("reset class=" + System.getProperty("jdk.module.main.class"));
        System.out.println("reset command=" + System.getProperty("sun.java.command"));
    }
}
class Manifest {
    public static void main(String[] args) {
        System.out.println("manifest");
        System.out.println(Manifest.class.getModule().getName());
    }
}
JAVA
javac --release 11 -d "$work/classes" "$work/module-info.java" "$work/Entry.java"
jar --create --file "$work/app.jar" --main-class launch.Entry --module-version 3.4 -C "$work/classes" .
mkdir "$work/META-INF"
printf 'Manifest-Version: 1.0\r\nMain-Class: launch.Manifest\r\n\r\n' >"$work/META-INF/MANIFEST.MF"
(cd "$work" && zip -q app.jar META-INF/MANIFEST.MF)
args=("a b" "" 日本)
for mode in classpath named; do
    flags=()
    launch=(-jar "$work/app.jar")
    if [[ $mode == named ]]; then
        flags=(--module-path "$work/modules")
        launch=(--module-path "$work/app.jar" -m probe)
    fi
    "$java" "${launch[@]}" "${args[@]}" >"$work/ref"
    "$cli" wasm --java-version "$version" "${flags[@]}" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run --java-version "$version" "${flags[@]}" "$work/app.jar" -- "${args[@]}" >"$work/direct"
    mv "$work/app.jar" "$work/app.hidden"
    "$cli" run "$work/app.wasm" -- "${args[@]}" >"$work/actual"
    mv "$work/app.hidden" "$work/app.jar"
    diff -u "$work/ref" "$work/direct"
    diff -u "$work/ref" "$work/actual"
    echo "PASS module entry $mode (Java $version)"
done
