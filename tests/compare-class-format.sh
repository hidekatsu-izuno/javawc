#!/usr/bin/env bash
# Exercise the same malformed bytes through archive lookup and defineClass.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -g -d "$work/classes" tests/fixtures/ClassFormatProbe.java
dir=$work/classes/format
patch_bytes() {
    printf '%b' "$3" | dd of="$dir/$1.class" bs=1 seek="$2" conv=notrunc status=none
}
patch_bytes Magic 0 '\000'
truncate -s 3 "$dir/Header.class"
truncate -s -1 "$dir/Body.class"
printf '\000' >>"$dir/Extra.class"
patch_bytes PoolSize 8 '\000\000'
patch_bytes Tag 10 '\143'
patch_bytes Slot 8 '\000\002\005'
patch_bytes Text 10 '\001\000\001\000'
names=(Magic Header Body Extra PoolSize Tag Slot Text)
javac --release 8 -Xlint:-options -d "$work/generator" tests/fixtures/ClassFormatCases.java
"$java" -cp "$work/generator" ClassFormatCases "$dir" "$version" >"$work/cases"
mapfile -t cases <"$work/cases"
names+=("${cases[@]}")
# Instance constants are ignored, arrays can appear in Exceptions and
# non-final static fields can have valid ConstantValue attributes.
valid=(StaticByte StaticText Instance ExceptionsArray)
if [[ $version == 8 ]]; then
    # Java 8 accepts repeated class, method and field Signature attributes.
    valid+=(DuplicateFieldSignature DuplicateMethodSignature DuplicateSignature)
fi
for name in "${names[@]}"; do cp "$dir/$name.class" "$dir/$name.bin"; done
compare() {
    local app=$1 layout=$2
    "$java" -jar "$app" >"$work/unused.ref"
    "$java" -jar "$app" "${names[@]}" >"$work/ref"
    for name in "${valid[@]}"; do
        [[ $(grep -Fxc "class format.$name" "$work/ref") == 4 ]]
    done
    [[ $(grep -c '^java.lang.ClassFormatError:' "$work/ref") == $((4 + 4 * (${#names[@]} - ${#valid[@]}))) ]]
    "$cli" compile --java-version "$version" "$app" -o "$work/app.wasm"
    mv "$app" "$work/saved.jar"
    "$cli" run "$work/app.wasm" >"$work/unused"
    diff -u "$work/unused.ref" "$work/unused"
    "$cli" run "$work/app.wasm" -- "${names[@]}" >"$work/out"
    diff -u "$work/ref" "$work/out"
    "$cli" run "$work/app.wasm" -- virtual >"$work/headers"
    grep -qx 'virtual headers' "$work/headers"
    echo "PASS ClassFormatProbe ($layout, Java $version, ${#names[@]} cases)"
}

if [[ -z ${1:-} ]]; then
    jar cfe "$work/app.jar" format.ClassFormatProbe -C "$work/classes" .
    compare "$work/app.jar" JAR
    exit 0
fi

# Keep the application in the launcher classes directory and all invalid
# dependencies, including their original byte resources, in one nested JAR.
loader=$(realpath "$1")
(cd "$work" && jar xf "$loader" org META-INF)
mkdir -p "$work/lib/format"
for name in "${names[@]}"; do
    mv "$dir/$name.class" "$dir/$name.bin" "$work/lib/format/"
done
jar cf "$work/dependency.jar" -C "$work/lib" .
for layout in BOOT-INF WEB-INF; do
    launcher=JarLauncher ext=jar
    if [[ $layout == WEB-INF ]]; then launcher=WarLauncher ext=war; fi
    mkdir -p "$work/$layout/lib"
    cp "$work/dependency.jar" "$work/$layout/lib/"
    cp -r "$work/classes" "$work/$layout/classes"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: format.ClassFormatProbe\n' "$launcher" >"$work/manifest"
    jar c0fm "$work/app.$ext" "$work/manifest" -C "$work" org -C "$work" META-INF -C "$work" "$layout"
    compare "$work/app.$ext" "$launcher"
done
