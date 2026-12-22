#!/usr/bin/env bash
# Put the nestmate that overrides hashCode and equals in a separate library.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
reference_java=$(command -v "${JAVAWC_REFERENCE_JAVA:-java}")
version=$("$reference_java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release "$version" -d "$work/app" tests/fixtures/CopiesListProbe.java
cd "$work"
jar xf "$loader"
package=org.springframework.boot.loader
if [[ -f org/springframework/boot/loader/launch/JarLauncher.class ]]; then
    package+=.launch
fi
for kind in Jar War; do
    if [[ $kind == Jar ]]; then prefix=BOOT-INF; else prefix=WEB-INF; fi
    mkdir -p "$prefix/classes" "$prefix/lib"
    cp app/CopiesListProbe.class "$prefix/classes/"
    jar cf "$prefix/lib/token.jar" -C app 'CopiesListProbe$Token.class'
    printf 'Main-Class: %s.%sLauncher\nStart-Class: CopiesListProbe\n' "$package" "$kind" >manifest
    archive="app.${kind,,}"
    jar c0fm "$archive" manifest org "$prefix"
    "$reference_java" -jar "$archive" >reference
    "$cli" wasm --command --java-version "$version" "$archive" -o "$kind.wasm"
    "$cli" run "$kind.wasm" -- >actual
    diff -u reference actual
    echo "PASS CopiesListProbe ($kind launcher, nested token.jar, Java $version)"
done
