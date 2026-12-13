#!/usr/bin/env bash
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
reference=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$reference" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/root"
home="$work/home"
bundle="$work/bundle"
mkdir -p "$root/BOOT-INF/classes" "$root/extras" "$bundle/probe" "$bundle/lib/sub" "$home"
(cd "$root" && jar xf "$loader")
for key in A B; do
    printf 'public class Source { public static String value() { return "%s"; } }\n' "$key" >"$work/Source.java"
    javac --release 17 -d "$work/$key" "$work/Source.java"
    echo "$key" >"$work/$key/choice.txt"
done
javac --release 17 -cp "$work/A" -d "$bundle/probe" tests/fixtures/boot/NestedPathProbe.java
echo P >"$bundle/probe/choice.txt"
echo L >"$bundle/lib/choice.txt"
echo H >"$bundle/choice.txt"
echo X >"$root/extras/choice.txt"
echo C >"$root/BOOT-INF/classes/choice.txt"
# The explicitly selected JAR must apply the requested Java release.
printf 'public class Source { public static String value() { return "A21"; } }\n' >"$work/Source.java"
javac --release 21 -d "$work/A21" "$work/Source.java"
echo V >"$work/A21/choice.txt"
jar cf "$bundle/lib/z.jar" -C "$work/A" . --release 21 -C "$work/A21" .
jar cf "$bundle/lib/sub/a.zip" -C "$work/B" .
jar c0f "$home/tools.jar" -C "$bundle" .
cat >"$work/manifest" <<'MANIFEST'
Main-Class: org.springframework.boot.loader.launch.PropertiesLauncher
Start-Class: NestedPathProbe
MANIFEST
printf 'loader.path=tools.jar!/probe,tools.jar!/lib\n' >"$root/loader.properties"
jar c0fm "$work/app.jar" "$work/manifest" -C "$root" .
compare() {
    local scenario=$1 paths=$2
    (cd "$home" && "$reference" "-Dloader.path=$paths" -jar ../app.jar) >"$work/reference"
    "$cli" run --java-version "$version" "-Dloader.home=$home" "-Dloader.path=$paths" "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS PropertiesLauncher nested $scenario (Java $version)"
}
compare prefix 'tools.jar!/probe,tools.jar!/lib'
compare overlap 'tools.jar!/lib/z.jar,tools.jar!/probe,tools.jar!/lib,tools.jar!/lib/sub/a.zip'
compare root 'tools.jar!/probe,tools.jar!/'
compare direct 'tools.jar!/probe,tools.jar'
compare url "jar:file:$home/tools.jar!/probe,jar:file:$home/tools.jar!/lib/"
(cd "$home" && "$reference" -jar ../app.jar >../expected &&
    "$cli" compile --java-version "$version" ../app.jar -o ../app.wasm)
mv "$home" "$work/moved"
mv "$work/app.jar" "$work/moved/"
"$cli" run "$work/app.wasm" >"$work/result"
diff -u "$work/expected" "$work/result"
echo "PASS PropertiesLauncher standalone nested paths (Java $version)"
