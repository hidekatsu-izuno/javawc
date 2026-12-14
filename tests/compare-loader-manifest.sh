#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/deployment
mkdir -p "$root/lib" "$root/config"
printf 'package payload; public class Message { static { System.out.println("transitive"); } }\n' >"$work/Message.java"
javac --release 8 -Xlint:-options -d "$work/T" "$work/Message.java"
javac --release 8 -Xlint:-options -d "$work/R" tests/fixtures/LoaderManifestProbe.java
for name in R A T B; do
    mkdir -p "$work/$name"
    printf '%s' "$name" >"$work/$name/shared.txt"
done
printf D >"$root/config/shared.txt"
printf Q >"$root/config/dir-only.txt"
touch "$work/A/first.txt" "$work/B/last.txt"
printf 'Class-Path: lib/a.jar lib/b.jar lib/a.jar\n' >"$work/root.mf"
printf 'Class-Path: absent.jar transitive%%20dep.jar ../config/\n' >"$work/a.mf"
printf 'Class-Path: a.jar\n' >"$work/t.mf"
jar cfm "$root/lib/transitive dep.jar" "$work/t.mf" -C "$work/T" .
jar cfm "$root/lib/a.jar" "$work/a.mf" -C "$work/A" .
jar cf "$root/lib/b.jar" -C "$work/B" .
jar cfem "$root/app.jar" LoaderManifestProbe "$work/root.mf" -C "$work/R" .
"$java" -jar "$root/app.jar" >"$work/ref"
"$cli" compile --java-version "$release" "$root/app.jar" -o "$work/app.wasm"
mv "$root" "$work/saved"
"$cli" run "$work/app.wasm" >"$work/out" || { cat "$work/out"; exit 1; }
diff -u "$work/ref" "$work/out"
echo "PASS LoaderManifestProbe (Java $release)"
