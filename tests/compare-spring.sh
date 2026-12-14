#!/usr/bin/env bash
# Run against unmodified Spring libraries already installed in a Maven repository.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO:-$HOME/.m2/repository}
version=$(javac -version | awk -F '[ .]' '{print $2}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case ${1:-core} in
    core) name=CoreProbe; modules=(core) ;;
    context) name=ContextProbe; modules=(core beans context expression aop) ;;
    injection) name=InjectionProbe; modules=(core beans context expression aop) ;;
    scan) name=ScanProbe; modules=(core beans context expression aop) ;;
    *) echo "usage: bash tests/compare-spring.sh [core|context|injection|scan] [--measure]" >&2; exit 2 ;;
esac
root="$work/root"
lib="$root/BOOT-INF/lib"
classes="$root/BOOT-INF/classes"
mkdir -p "$lib" "$classes"
tools="$repo/org/springframework/boot/spring-boot-loader-tools/4.2.0/spring-boot-loader-tools-4.2.0.jar"
unzip -p "$tools" META-INF/loader/spring-boot-loader.jar >"$work/loader.jar"
(cd "$root" && jar xf "$work/loader.jar")
for module in "${modules[@]}"; do
    cp "$repo/org/springframework/spring-$module/7.1.0/spring-$module-7.1.0.jar" "$lib/"
done
cp "$repo/commons-logging/commons-logging/1.4.0/commons-logging-1.4.0.jar" "$lib/"
if [[ $name != CoreProbe ]]; then
    for module in commons observation; do
        cp "$repo/io/micrometer/micrometer-$module/1.18.0/micrometer-$module-1.18.0.jar" "$lib/"
    done
fi
javac --release 17 -cp "$lib/*" -d "$classes" "tests/fixtures/boot/$name.java"
echo 'hello spring' >"$classes/message.txt"
main=$name
if [[ $name == ScanProbe ]]; then main=example.scan.ScanProbe; fi
printf 'Main-Class: org.springframework.boot.loader.launch.JarLauncher\nStart-Class: %s\n' "$main" >"$work/manifest"
jar c0fm "$work/app.jar" "$work/manifest" -C "$root" .
java -jar "$work/app.jar" >"$work/reference"
"$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
if [[ ${2:-} == --measure ]]; then
    export JAVAWC_AOT_CACHE_DIR="$work/cache"
    mkdir -m 700 "$JAVAWC_AOT_CACHE_DIR"
    stat -c 'Wasm %s bytes' "$work/app.wasm"
    for pass in cold warm1 warm2 warm3; do
        /usr/bin/time -f "$pass %e s %M KiB" "$cli" run "$work/app.wasm" -- >"$work/actual"
        diff -u "$work/reference" "$work/actual"
        find "$JAVAWC_AOT_CACHE_DIR" -type f -size +0c -printf '%i %T@ %s %p\n' |
            sort >"$work/$pass"
        test -s "$work/$pass"
        if [[ $pass != cold ]]; then diff -u "$work/cold" "$work/$pass"; fi
    done
else
    "$cli" run "$work/app.wasm" -- >"$work/actual"
    diff -u "$work/reference" "$work/actual"
fi
echo "PASS $name (Java $version)"
