#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/lib" tests/fixtures/JmxLocalObserver.java
jar cf "$work/observer.jar" -C "$work/lib" .
javac --release 8 -Xlint:-options -cp "$work/observer.jar" -d "$work/app" tests/fixtures/JmxLocalObserverProbe.java
printf 'Main-Class: JmxLocalObserverProbe\nClass-Path: observer.jar\n\n' >"$work/manifest"
jar cfm "$work/app.jar" "$work/manifest" -C "$work/app" .
"${JAVAWC_REFERENCE_JAVA:-java}" -jar "$work/app.jar" >"$work/expected"
target/debug/javawc-cli wasm --java-version 25 "$work/app.jar" -o "$work/app.wasm"
# Only the combined Wasm is available at runtime.
mv "$work/observer.jar" "$work/observer.hidden"
mv "$work/app.jar" "$work/app.hidden"
target/debug/javawc-cli run "$work/app.wasm" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS JmxLocalObserverProbe (Java 25)'
