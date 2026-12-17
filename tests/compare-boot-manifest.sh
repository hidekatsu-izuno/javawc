#!/usr/bin/env bash
# Compare URLClassLoader expansion inside the PropertiesLauncher child loader.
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
app="$root/BOOT-INF/classes"
home="$work/home"
mkdir -p "$home/plugins" "$home/lib" "$home/loose files" "$app" "$work/api" "$work/other"
(cd "$root" && jar xf "$loader")
cat >"$work/Selection.java" <<'JAVA'
public class Selection { public static String value() { return "transitive"; } }
JAVA
cat >"$work/Indirect.java" <<'JAVA'
public class Indirect { public static String value() { return "directory"; } }
JAVA
javac --release 17 -d "$work/api" "$work/Selection.java" "$work/Indirect.java"
mv "$work/api/Indirect.class" "$home/loose files/"
sed -i 's/transitive/explicit/' "$work/Selection.java"
javac --release 17 -d "$work/other" "$work/Selection.java"
javac --release 17 -cp "$work/api:$home/loose files" -d "$app" tests/fixtures/boot/BootManifestProbe.java
echo D >"$home/loose files/order.txt"
echo yes >"$home/loose files/indirect.txt"
echo A >"$work/api/order.txt"
echo B >"$work/other/order.txt"
# The same JAR can appear independently on the parent and child paths.
echo S >"$work/order.txt"
jar cf "$home/shared.jar" -C "$work" order.txt
echo P >"$work/order.txt"
echo C >"$app/order.txt"
printf 'Class-Path: ../plugins/entry.jar ../loose%%20files/\n' >"$work/api.mf"
jar cfm "$home/lib/api.jar" "$work/api.mf" -C "$work/api" .
jar cf "$home/plugins/other.jar" -C "$work/other" .
printf 'Class-Path: jar:file:missing-separator.jar\n' >"$work/bad.mf"
jar cfm "$home/lib/bad.jar" "$work/bad.mf" -C "$work" order.txt
printf 'Class-Path: ../lib/bad.jar ../lib/api.jar missing.jar ../shared.jar ../loose%%20files/ ../lib/api.jar\n' >"$work/entry.mf"
jar cfm "$home/plugins/entry.jar" "$work/entry.mf" -C "$work" order.txt
printf 'Main-Class: org.springframework.boot.loader.launch.PropertiesLauncher\nStart-Class: BootManifestProbe\nClass-Path: home/shared.jar\n' >"$work/app.mf"
echo 'loader.path=plugins/entry.jar,plugins/other.jar,lib/api.jar' >"$root/loader.properties"
jar c0fm "$work/app.jar" "$work/app.mf" -C "$root" .
(
    cd "$home"
    "$reference" -jar ../app.jar >../expected
    "$cli" inspect --resolve-class-path --java-version "$version" ../app.jar >../report
    # The first encounter wins even when an implicit dependency is explicitly
    # listed later. Only explicit paths contribute to getURLs().
    sed -n 's|^Dependency @external/[0-9]*/\([^:]*\):.*|\1|p' ../report >../libraries
    printf '%s\n' entry.jar api.jar 'loose files/' shared.jar other.jar >../ordered
    diff -u ../ordered ../libraries
    "$cli" compile --java-version "$version" ../app.jar -o ../app.wasm
)
"$cli" run --java-version "$version" "-Dloader.home=$home" "$work/app.jar" -- >"$work/direct"
diff -u "$work/expected" "$work/direct"
mv "$home" "$work/relocated"
mv "$work/app.jar" "$work/relocated/"
"$cli" run "$work/app.wasm" -- >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS PropertiesLauncher transitive manifest class path (Java $version)"
