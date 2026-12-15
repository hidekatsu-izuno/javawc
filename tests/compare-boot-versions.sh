#!/usr/bin/env bash
# Compare Boot directory roots and nested multi-release JARs in both layouts.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
reference=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$reference" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/launcher" "$work/app"
(cd "$work/launcher" && jar xf "$loader")
echo 'Multi-Release: true' >"$work/multi.mf"
for key in a b; do
    for release in 0 17 21 25; do
        dir="$work/$key"
        if (( release )); then dir="$dir/META-INF/versions/$release"; fi
        mkdir -p "$dir"
        echo "public class Choice { public static String value() { return \"$key$release\"; } }" >"$work/Choice.java"
        javac --release 17 -d "$dir" "$work/Choice.java"
        echo "$key$release" >"$dir/choice.txt"
        if (( release )); then echo "$release$key" >"$dir/only.txt"; fi
    done
    # Boot checks for the presence of the header in a nested library.
    if [[ $key == b ]]; then echo 'Multi-Release: false' >"$work/multi.mf"; fi
    jar cfm "$work/$key.jar" "$work/multi.mf" -C "$work/$key" .
done
# Same physical version tree with no Multi-Release attribute.
jar cf "$work/plain.jar" -C "$work/a" .
javac --release 17 -cp "$work/a.jar" -d "$work/app" tests/fixtures/boot/BootVersionedProbe.java
cp -r "$work/a/." "$work/app/"
# Reverse the directory order relative to the dependency JARs.
compare() {
    local ext=$1 path=$2 launcher=$3
    local root="$work/$ext" archive="$work/app.$ext"
    mkdir -p "$root/$path/lib"
    cp -r "$work/launcher/." "$root/"
    cp -r "$work/app" "$root/$path/classes"
    cp "$work/a.jar" "$work/b.jar" "$work/plain.jar" "$root/$path/lib/"
    local outer=true
    if [[ $ext == war ]]; then outer=false; fi
    cat >"$work/manifest" <<MANIFEST
Main-Class: org.springframework.boot.loader.launch.$launcher
Start-Class: BootVersionedProbe
Multi-Release: $outer
MANIFEST
    local entries=("$path/classes" "$path/lib/b.jar" "$path/lib/a.jar")
    if [[ $ext == war ]]; then entries=("$path/lib/b.jar" "$path/classes" "$path/lib/a.jar"); fi
    entries+=("$path/lib/plain.jar")
    (cd "$root" && jar c0fm "$archive" "$work/manifest" org META-INF "${entries[@]}")
    "$reference" -jar "$archive" "$path" >"$work/expected"
    "$cli" compile --java-version "$version" "$archive" -o "$archive.wasm"
    mv "$archive" "$archive.removed"
    "$cli" run "$archive.wasm" -- "$path" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS BootVersionedProbe ($launcher, Java $version)"
}
compare jar BOOT-INF JarLauncher
compare war WEB-INF WarLauncher
