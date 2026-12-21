#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
echo 'package jakarta.example.extension; public class Widget {}' >"$work/Widget.java"
javac --release 11 -d "$work/classes" "$work/Widget.java" tests/fixtures/JakartaLoaderProbe.java
jar cfe "$work/app.jar" JakartaLoaderProbe -C "$work/classes" .
legacy=javax.example.extension.Widget
# OpenJDK sees only the deployed spelling. Disabled translation must preserve
# both missing resource lookups and the VM's class definition name check.
java -jar "$work/app.jar" jakarta.example.extension.Widget >"$work/expected"
"$cli" run "$work/app.jar" -- "$legacy" >"$work/on"
diff -u "$work/expected" "$work/on"
java -jar "$work/app.jar" "$legacy" >"$work/expected"
"$cli" run --disable-javax-to-jakarta "$work/app.jar" -- "$legacy" >"$work/off"
diff -u "$work/expected" "$work/off"
echo 'PASS JakartaLoaderProbe (URLClassLoader, byte[], ByteBuffer, on/off)'
