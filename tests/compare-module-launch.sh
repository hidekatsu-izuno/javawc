#!/usr/bin/env bash
# The same modular JAR may be launched via its manifest or as a named module.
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
class Absent extends Exception {}
class Parent extends Absent {
    public static void main(String[] args) {}
}
class Signature {
    static { System.out.println("unexpected initialization"); }
    public Absent[] unused() { return null; }
    public static void main(String[] args) {}
}
class Entry {
    public static void main(String[] args) throws Absent {}
}
class Missing {
    public static void main(String[] args) {}
}
JAVA
javac --release 11 -d "$work/classes" "$work/module-info.java" "$work/Entry.java"
mv "$work/classes/launch/Absent.class" "$work/"
failed=0
for entry in Signature Entry Parent Missing; do
    jar cfe "$work/app.jar" "launch.$entry" -C "$work/classes" .
    if [[ $entry == Missing ]]; then
        # Keep both Main-Class and ModuleMainClass intact.
        zip -qd "$work/app.jar" launch/Missing.class
    fi
    for mode in named classpath; do
        flags=()
        launch=(-jar "$work/app.jar")
        if [[ $mode == named ]]; then
            flags=(--module-path "$work/modules")
            launch=(--module-path "$work/app.jar" -m probe)
        fi
        expected=0 actual=0
        "$java" "${launch[@]}" >"$work/j.out" 2>"$work/j.err" || expected=$?
        [[ $expected == 1 && ! -s $work/j.out && -s $work/j.err ]]
        "$cli" wasm --java-version "$version" "${flags[@]}" "$work/app.jar" -o "$work/app.wasm"
        mv "$work/app.jar" "$work/app.hidden"
        "$cli" run "$work/app.wasm" >"$work/w.out" 2>"$work/w.err" || actual=$?
        mv "$work/app.hidden" "$work/app.jar"
        if diff -u "$work/j.out" "$work/w.out" && diff -u "$work/j.err" "$work/w.err" && [[ $actual == "$expected" ]]; then
            echo "PASS $entry $mode (Java $version)"
        else
            echo "FAIL $entry $mode (Java $version, exit $actual)" >&2
            failed=1
        fi
    done
done
exit "$failed"
