#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
loader=$(realpath "${1:?supply spring-boot-loader.jar}")
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for value in 1 2; do
    echo "public class Shadow { public static int value() { return $value; } }" >"$work/Shadow.java"
    javac --release 17 -d "$work/$value" "$work/Shadow.java"
done
javac --release 17 -cp "$work/1" -d "$work/classes" tests/fixtures/boot/ResourceOrderProbe.java
cd "$work"
printf C >classes/marker.txt
mkdir -p root/BOOT-INF/lib
(cd root && jar xf "$loader")
cp -r classes root/BOOT-INF/classes
printf R >root/marker.txt
python3 - <<'PY'
from zipfile import ZipFile, ZIP_DEFLATED
import warnings
warnings.filterwarnings('ignore', message='Duplicate name:')
for name in ['z', 'a']:
    with ZipFile('root/BOOT-INF/lib/' + name + '.jar', 'w') as z:
        z.writestr('marker.txt', name)
        z.writestr('folder/', '')
        z.writestr('folder/file.txt', name)
        z.writestr('shared.txt', name.upper(), ZIP_DEFLATED)
        z.writestr('shared.txt', name)
        if name == 'z':
            z.writestr('only.txt', '!')
# Repeat a class with the same relative hash order as the resources in a.jar.
with ZipFile('root/BOOT-INF/lib/code.jar', 'w') as z:
    z.writestr('marker.txt', 'c')
    z.writestr('folder/', '')
    z.writestr('folder/file.txt', 'c')
    z.write('1/Shadow.class', 'Shadow.class', ZIP_DEFLATED)
    z.write('2/Shadow.class', 'Shadow.class')
PY
printf 'Class-Path: root/BOOT-INF/lib/z.jar root/BOOT-INF/lib/a.jar root/BOOT-INF/lib/code.jar root/BOOT-INF/lib/z.jar\n' >plain.mf
jar cfme plain.jar plain.mf ResourceOrderProbe -C classes .
printf 'Main-Class: org.springframework.boot.loader.launch.JarLauncher\nStart-Class: ResourceOrderProbe\n' >boot.mf
jar c0fm boot.jar boot.mf -C root org -C root marker.txt -C root BOOT-INF/classes -C root BOOT-INF/lib/z.jar -C root BOOT-INF/lib/a.jar -C root BOOT-INF/lib/code.jar
for kind in boot plain; do
    "$java" -jar "$kind.jar" >expected
    grep -qx "count=2" expected
    case "$kind" in
        boot) grep -qx "class=1" expected ;;
        plain) grep -qx "class=2" expected ;;
    esac
    "$cli" compile --java-version "$version" "$kind.jar" -o "$kind.wasm"
    mv "$kind.jar" "$kind.hidden"
    mv root hidden
    "$cli" run "$kind.wasm" >actual
    mv hidden root
    diff -u expected actual
    echo "PASS ResourceOrderProbe ($kind, Java $version)"
done
