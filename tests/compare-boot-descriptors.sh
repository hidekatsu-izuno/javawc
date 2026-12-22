#!/usr/bin/env bash
# Compare resolution across the application and a nested library with Boot's own launcher.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case ${2:-} in
    '') probe=ResolveDescriptorsProbe ;;
    --reveal-direct) probe=RevealDirectProbe ;;
    *) echo "Unexpected option: $2" >&2; exit 2 ;;
esac
javac --release "$version" -d "$work/classes" "tests/fixtures/$probe.java"
mkdir "$work/library"
if [[ $probe == RevealDirectProbe ]]; then
    mv "$work/classes/RevealDirectProbe\$Getter.class" "$work/library/"
else
    mv "$work/classes/DescriptorHidden.class" "$work/library/hidden.bin"
    mv "$work/classes/ResolveDescriptorsProbe\$Lazy.class" "$work/library/"
fi
jar cf "$work/types.jar" -C "$work/library" .
for kind in jar war; do
    path=BOOT-INF
    launcher=JarLauncher
    if [[ $kind == war ]]; then path=WEB-INF; launcher=WarLauncher; fi
    root="$work/$kind"
    archive="$work/probe.$kind"
    mkdir -p "$root/$path/lib"
    cp -r "$work/classes" "$root/$path/classes"
    cp "$work/types.jar" "$root/$path/lib/"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: %s\n' \
        "$launcher" "$probe" >"$work/manifest"
    (cd "$root" && jar xf "$loader" && jar c0fm "$archive" "$work/manifest" org "$path")
    "$java" -jar "$archive" >"$work/reference"
    "$cli" wasm --command --java-version "$version" "$archive" -o "$archive.wasm"
    mv "$archive" "$archive.hidden"
    "$cli" run "$archive.wasm" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $launcher $probe (Java $version)"
done
