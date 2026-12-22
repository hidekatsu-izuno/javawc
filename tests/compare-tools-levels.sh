#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 17 -d "$work/classes" tests/fixtures/ToolsLevelsProbe.java
jar cfe "$work/app.jar" ToolsLevelsProbe -C "$work/classes" .
mkdir "$work/ref"
for name in Legacy Mixed DefaultTarget Conflict TooOld Command; do
    echo "public class $name { public static int value() { return 42; } }" > "$work/ref/$name.java"
done
cat > "$work/ref/TextBlock.java" <<'JAVA'
public class TextBlock {
    public static String value() {
        return """
               hello
               """;
    }
}
JAVA
cp -r "$work/ref" "$work/guest"
java -jar "$work/app.jar" "$work/ref" >"$work/expected"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/guest::/work" "$work/app.jar" -- /work >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS ToolsLevelsProbe'
