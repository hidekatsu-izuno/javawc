#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
loader=$(realpath "${1:?supply spring-boot-loader.jar}")
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
cli=$(realpath target/debug/javawc-cli)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 17 -d "$work/compiled" tests/fixtures/boot/BootServiceProbe.java
cd "$work"
mkdir -p root/META-INF/services app/META-INF/services
(cd root && jar xf "$loader" org)
service='META-INF/services/BootServiceProbe$Plugin'
cp compiled/BootServiceProbe\${Plugin,ChildOnly,Parent}.class root/
cp compiled/BootServiceProbe{,\$App}.class app/
echo 'BootServiceProbe$Parent' >"root/$service"
echo 'BootServiceProbe$First' >'root/META-INF/services/BootServiceProbe$ChildOnly'
printf '%s\n' 'BootServiceProbe$Parent' 'BootServiceProbe$App' >"app/$service"
for item in First Last; do
    mkdir -p "$item/META-INF/services"
    cp "compiled/BootServiceProbe\$$item.class" "$item/"
    printf '%s\n' 'BootServiceProbe$App' "BootServiceProbe\$$item" >"$item/$service"
    jar cf "$item.jar" -C "$item" .
done
for kind in jar war; do
    if [[ $kind == jar ]]; then
        path=BOOT-INF launcher=JarLauncher
    else
        path=WEB-INF launcher=WarLauncher
    fi
    mkdir -p "root/$path/lib"
    cp -r app "root/$path/classes"
    cp First.jar "root/$path/lib/z.jar"
    cp Last.jar "root/$path/lib/a.jar"
    printf 'Main-Class: org.springframework.boot.loader.launch.%s\nStart-Class: BootServiceProbe\n' "$launcher" >manifest
    (cd root && jar c0fm "../app.$kind" ../manifest org META-INF/services *.class \
        "$path/classes" "$path/lib/z.jar" "$path/lib/a.jar")
    "$java" -jar "app.$kind" >expected
    grep -qx 'system/parent/true' expected
    grep -qx 'context/last/false' expected
    "$cli" wasm --command --java-version "$version" "app.$kind" -o "$kind.wasm"
    mv "app.$kind" "saved-$kind"
    "$cli" run "$kind.wasm" >actual
    diff -u expected actual
    echo "PASS BootServiceProbe ($launcher, Java $version)"
done
