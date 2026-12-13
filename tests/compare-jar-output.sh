#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac -Xlint:-options --release 8 -d "$work/classes" tests/fixtures/JarOutputStreamProbe.java
# ClassLoader exposes virtual .class resources. Package the executable bytes as data.
mv "$work/classes/GeneratedMain.class" "$work/classes/GeneratedMain.bin"
jar cfe "$work/app.jar" JarOutputStreamProbe -C "$work/classes" JarOutputStreamProbe.class -C "$work/classes" GeneratedMain.bin
java -jar "$work/app.jar" | java -cp "$work/classes" JarOutputReader "$work/read.jar" >"$work/expected"
for version in "${@:-25}"; do
    "$cli" run --java-version "$version" "$work/app.jar" >"$work/output"
    java -cp "$work/classes" JarOutputReader "$work/read.jar" <"$work/output" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS JarOutputStreamProbe (Java $version)"
done
"$cli" run "$work/app.jar" -- executable | base64 -d >"$work/generated.jar"
java -jar "$work/generated.jar" >"$work/jvm"
grep -qx 'generated 42' "$work/jvm"
"$cli" run "$work/generated.jar" >"$work/wasm"
diff -u "$work/jvm" "$work/wasm"
echo "PASS generated executable JAR (OpenJDK and javawc)"
