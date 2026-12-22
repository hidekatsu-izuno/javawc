#!/usr/bin/env bash
set -euo pipefail
tools=$(realpath "${1:?specify spring-boot-loader-tools.jar}")
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
unzip -p "$tools" META-INF/loader/spring-boot-loader.jar >"$work/loader.jar"
javac --release 17 -d "$work/root" tests/fixtures/SystemLoaderProbe.java tests/fixtures/SystemLoaderAgent.java
javac --release 17 -d "$work/app" tests/fixtures/boot/SystemLoaderBootProbe.java
printf 'S' >"$work/root/data.bin"
printf 'C' >"$work/app/child.bin"
(cd "$work/root" && jar xf "$work/loader.jar" org META-INF)
option='-Djava.system.class.loader=SystemLoaderProbe$Loader'
for ext in jar war; do
    if [[ $ext == jar ]]; then prefix=BOOT-INF launcher=JarLauncher
    else prefix=WEB-INF launcher=WarLauncher
    fi
    mkdir -p "$work/$prefix/classes"
    cp -r "$work/app/." "$work/$prefix/classes/"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: SystemLoaderBootProbe\n' "$launcher" >"$work/manifest"
    if [[ ${JAVAWC_TEST_LOADER_AGENT:-0} == 1 ]]; then
        echo 'Launcher-Agent-Class: SystemLoaderAgent' >>"$work/manifest"
    fi
    jar c0fm "$work/app.$ext" "$work/manifest" -C "$work/root" . -C "$work" "$prefix"
    "$java" -Xshare:off "$option" -jar "$work/app.$ext" >"$work/expected"
    "$cli" wasm --command --java-version "$version" "$option" "$work/app.$ext" -o "$work/probe.wasm"
    mv "$work/app.$ext" "$work/removed.$ext"
    "$cli" run "$work/probe.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $launcher custom system loader (Java $version)"
done
