#!/usr/bin/env bash
# Use Boot's launcher from the supplied archive for the OpenJDK runs.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
root=$PWD
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
reference_java=$(command -v "${JAVAWC_REFERENCE_JAVA:-java}")
version=$("$reference_java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
version=${version#1.}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$work" && jar xf "$loader")
prefix=org.springframework.boot.loader
if [[ -f "$work/org/springframework/boot/loader/launch/JarLauncher.class" ]]; then
    prefix+=.launch
fi
probe=tests/fixtures/boot/BootTraceProbe.java
if [[ $version == 8 ]]; then
    # Preserve source lines while omitting the two Java 9 APIs.
    sed 's/frame + " | " + frame.getClassLoaderName()/frame/;s/new String(resource.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8)/resource.read()/' \
        "$probe" >"$work/BootTraceProbe.java"
    probe="$work/BootTraceProbe.java"
fi
javac -Xlint:-options --release "$version" -d "$work/classes" "$probe"
jar cf "$work/trace.jar" -C "$work/classes" 'BootTraceProbe$Library.class'
cd "$work"
for mode in JarLauncher WarLauncher PropertiesLauncher External; do
    launcher=$mode
    extra=()
    if [[ $mode == External ]]; then
        launcher=PropertiesLauncher
        mkdir "$work/plugins"
        echo sample >"$work/plugins/resource.txt"
        printf 'loader.path=plugins/\n' >"$work/loader.properties"
        extra=(-C "$work" loader.properties)
    fi
    path=BOOT-INF
    ext=jar
    if [[ $launcher == WarLauncher ]]; then
        path=WEB-INF
        ext=war
    fi
    mkdir -p "$work/$path"/{lib,classes}
    cp "$work/trace.jar" "$work/$path/lib/"
    cp "$work/classes/BootTraceProbe.class" "$work/$path/classes/"
    printf 'Main-Class: %s.%s\nStart-Class: BootTraceProbe\n' \
        "$prefix" "$launcher" >"$work/manifest"
    app="$work/app.$ext"
    jar c0fm "$app" "$work/manifest" -C "$work" org -C "$work" META-INF -C "$work" "$path" "${extra[@]}"
    expected=0 actual=0
    "$reference_java" -jar "$app" >"$work/reference" 2>"$work/reference.err" || expected=$?
    "$cli" wasm --command --java-version "$version" "$app" -o "$work/app.wasm"
    mv "$app" "$work/saved-$mode.$ext"
    if [[ $mode == External ]]; then mv "$work/plugins" "$work/removed"; fi
    "$cli" run "$work/app.wasm" -- >"$work/actual" 2>"$work/actual.err" || actual=$?
    diff -u "$work/reference" "$work/actual"
    diff -u "$work/reference.err" "$work/actual.err"
    [[ $expected == 1 && $actual == "$expected" ]]
    echo "PASS $mode initialization, lookup and uncaught traces (Java $version)"
done

(cd "$root" && bash tests/compare-boot-main.sh "$loader")
