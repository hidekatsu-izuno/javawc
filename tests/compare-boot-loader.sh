#!/usr/bin/env bash
# Exercise a custom class loader rooted inside a nested application library.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
reference_java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$reference_java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case ${2:-} in
    "") probe=UrlLoaderOverrideProbe ;;
    --initializer) probe=SelfLoaderProbe ;;
    --lookup) probe=lookup.LookupLoaderProbe ;;
    *) echo "Unknown loader probe $2" >&2; exit 2 ;;
esac
javac --release 17 -d "$work/classes" "tests/fixtures/${probe##*.}.java"
if [[ $probe == lookup.LookupLoaderProbe ]]; then
    # Define the same bytes as a named class and a hidden class at runtime.
    mv "$work/classes/lookup/Payload.class" "$work/classes/lookup/payload.bin"
    printf Q >"$work/classes/lookup/marker.txt"
fi
printf Z >"$work/classes/marker.txt"
jar cf "$work/probe.jar" -C "$work/classes" .

compare_archive() {
    local archive=$1
    "$reference_java" -jar "$archive" >"$work/reference"
    "$cli" wasm --command --java-version "$version" "$archive" -o "$archive.wasm"
    mv "$archive" "$archive.hidden"
    "$cli" run "$archive.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
}

if [[ $probe == lookup.LookupLoaderProbe ]]; then
    jar cfe "$work/plain.jar" "$probe" -C "$work/classes" .
    compare_archive "$work/plain.jar"
    echo "PASS plain JAR $probe (Java $version)"
fi

compare_loader() {
    local ext=$1 prefix=$2 launcher=$3
    local root="$work/$ext" archive="$work/app.$ext"
    mkdir -p "$root/$prefix/lib" "$root/$prefix/classes"
    # The child loader starts at the nested library, not at the outer classes directory.
    printf X >"$root/$prefix/classes/marker.txt"
    if [[ $probe == lookup.LookupLoaderProbe ]]; then
        printf S >"$root/marker.txt"
    fi
    (cd "$root" && jar xf "$loader" org META-INF)
    cp "$work/probe.jar" "$root/$prefix/lib/"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: %s\n' \
        "$launcher" "$probe" >"$work/manifest"
    jar c0fm "$archive" "$work/manifest" -C "$root" .
    compare_archive "$archive"
    echo "PASS $launcher nested $probe (Java $version)"
}
compare_loader jar BOOT-INF JarLauncher
compare_loader war WEB-INF WarLauncher
