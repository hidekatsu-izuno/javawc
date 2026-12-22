#!/usr/bin/env bash
set -euo pipefail
loader=$(realpath "${1:?supply path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=BootChildLoaderProbe
if [[ ${2:-} == --cache ]]; then probe=BootConnectionProbe; fi
if [[ ${2:-} == --constructed ]]; then probe=BootConstructedLoaderProbe; fi
if [[ ${2:-} == --archive-package ]]; then probe=BootArchivePackageProbe; fi
javac --release 17 -cp "$loader" -d "$work/classes" "tests/fixtures/boot/$probe.java"
cd "$work"
for name in App Library; do
    echo "package sample; public class $name { static { System.out.println(\"init $name\"); } }" >"$name.java"
done
javac --release 17 -d classes App.java
javac --release 17 -d library Library.java
printf A >classes/marker.txt
printf L >library/marker.txt
printf 'Implementation-Title: inner\nSealed: true\n' >inner.mf
jar cfm nested.jar inner.mf -C library .
mkdir root
(cd root && jar xf "$loader" org META-INF)
compare() {
    local ext=$1 prefix=$2 launcher=$3
    mkdir -p "root/$prefix/lib"
    cp -R classes "root/$prefix/"
    cp nested.jar "root/$prefix/lib/child lib.jar"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: %s\n' "$launcher" "$probe" >manifest
    jar c0fm "app.$ext" manifest -C root .
    "$java" -jar "app.$ext" >reference
    "$cli" wasm --command --java-version "$version" "app.$ext" -o app.wasm
    mv "app.$ext" "saved.$ext"
    mv "root/$prefix" "$prefix"
    "$cli" run app.wasm >actual || { cat actual; exit 1; }
    diff -u reference actual
    echo "PASS $probe ($launcher, Java $version)"
}
compare jar BOOT-INF JarLauncher
compare war WEB-INF WarLauncher
