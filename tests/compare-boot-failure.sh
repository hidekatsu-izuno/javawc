#!/usr/bin/env bash
# Exercise a real Spring Boot launcher and a failure thrown from a nested JAR.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
reference_java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$reference_java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$work" && jar xf "$loader")
javac --release 17 -d "$work/classes" tests/fixtures/boot/BootFailureProbe.java
jar cf "$work/source.jar" -C "$work/classes" 'BootFailureProbe$FailureSource.class'
for launcher in JarLauncher WarLauncher PropertiesLauncher; do
    path=BOOT-INF
    ext=jar
    if [[ $launcher == WarLauncher ]]; then
        path=WEB-INF
        ext=war
    fi
    mkdir -p "$work/$path"/{lib,classes}
    cp "$work/source.jar" "$work/$path/lib/"
    cp "$work/classes"/BootFailureProbe{,'$Broken'}.class "$work/$path/classes/"
    app="$work/app.$ext"
    for main in BootFailureProbe 'BootFailureProbe$Broken'; do
        printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: %s\n' \
            "$launcher" "$main" >"$work/manifest"
        jar c0fm "$app" "$work/manifest" -C "$work" org -C "$work" META-INF -C "$work" "$path"
        "$cli" wasm --command --java-version "$version" "$app" -o "$work/app.wasm"
        modes=(checked error wrapped)
        if [[ $main == *Broken ]]; then modes=(initialization); fi
        for mode in "${modes[@]}"; do
            expected=0 actual=0
            "$reference_java" -jar "$app" "$mode" >"$work/reference" 2>"$work/reference.err" || expected=$?
            "$cli" run "$work/app.wasm" -- "$mode" >"$work/actual" 2>"$work/actual.err" || actual=$?
            diff -u "$work/reference" "$work/actual"
            diff -u "$work/reference.err" "$work/actual.err"
            [[ $expected == 1 && $actual == "$expected" ]]
            echo "PASS $launcher $mode (Java $version)"
        done
    done
done
