#!/usr/bin/env bash
# The same package is defined by both the parent and the Boot application loader.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
jar xf "$loader"
cat >Parent.java <<'JAVA'
package shared;
public class Parent {
    public static Throwable trace() { return new Throwable(); }
    public static native void unlinked();
    public static StackTraceElement walk() {
        return StackWalker.getInstance().walk(s -> s.findFirst().get()).toStackTraceElement();
    }
}
JAVA
cat >Entry.java <<'JAVA'
package shared;
public class Entry {
    public static void main(String[] args) {
        for (StackTraceElement frame : Library.trace().getStackTrace()) {
            if (frame.getClassName().startsWith("shared.")) {
                System.out.println(frame + " | " + frame.getClassLoaderName());
            }
        }
        System.out.println("walker " + Parent.walk().getClassLoaderName());
        try {
            Parent.unlinked();
        } catch (UnsatisfiedLinkError missing) {
            StackTraceElement frame = missing.getStackTrace()[0];
            System.out.println(frame + " | " + frame.getClassLoaderName());
        }
    }
}
class Library {
    static Throwable trace() { return Parent.trace(); }
}
JAVA
javac --release 11 -d classes Parent.java Entry.java
mkdir shared
mv classes/shared/Parent.class shared/
jar cf nested.jar -C classes shared/Library.class
mkdir -p app/shared
mv classes/shared/Entry.class app/shared/
for kind in jar war; do
    path=BOOT-INF launcher=JarLauncher
    if [[ $kind == war ]]; then path=WEB-INF launcher=WarLauncher; fi
    mkdir -p "$path/lib"
    cp nested.jar "$path/lib/"
    cp -r app "$path/classes"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: shared.Entry\n' "$launcher" >manifest
    jar c0fm "app.$kind" manifest org META-INF shared "$path"
    "$java" -jar "app.$kind" >ref
    [[ $(wc -l <ref) == 5 ]]
    grep -Fxq 'walker app' ref
    grep -Fxq 'shared.Parent.unlinked(Native Method) | app' ref
    "$cli" wasm --command --java-version "$version" "app.$kind" -o single.wasm
    "$cli" wasm --command --java-version "$version" --split-jar nested.jar "app.$kind" -o split.wasm
    mv "app.$kind" "saved.$kind"
    for image in single split; do
        "$cli" run --allow-dir "" "$image.wasm" >actual
        diff -u ref actual
        echo "PASS Boot trace loaders ($kind $image, Java $version)"
    done
done
