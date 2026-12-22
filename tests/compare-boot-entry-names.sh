#!/usr/bin/env bash
# Compare LauncherHelper's Main-Class spelling with Boot's Class.forName lookup.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
java=$(command -v "${JAVAWC_REFERENCE_JAVA:-java}")
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {sub(/^1\./,"",$3); print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
jar xf "$loader"
prefix=org/springframework/boot/loader
if [[ -f "$prefix/launch/JarLauncher.class" ]]; then prefix+=/launch; fi
cat >Main.java <<'JAVA'
package demo;
public class Main {
    static { System.out.println("initialized"); }
    public static void main(String[] args) throws Exception {
        Class<?> loaderType = Main.class.getClassLoader().getClass();
        System.out.println(loaderType.getName());
        System.out.println(loaderType.getClassLoader() == ClassLoader.getSystemClassLoader());
        System.out.println(Class.forName("LOADER_TYPE") == loaderType);
        System.out.println(loaderType.getModifiers());
        System.out.println(loaderType.getProtectionDomain().getCodeSource().getLocation() != null);
        Class<?> parent = loaderType.getSuperclass();
        System.out.println(parent.getName());
        System.out.println(parent.getModifiers());
        System.out.println(parent.getClassLoader() == ClassLoader.getSystemClassLoader());
        System.out.println(Class.forName(parent.getName()) == parent);
        System.out.println(parent.isInstance(Main.class.getClassLoader()));
        System.out.println(parent.isAssignableFrom(loaderType));
        System.out.println(parent.getSuperclass().getName());
        System.out.println(args[0]);
        try (java.io.InputStream in = Main.class.getResourceAsStream("value.bin")) {
            System.out.println(in.read());
        }
    }
}
JAVA
loader_type=org.springframework.boot.loader.LaunchedURLClassLoader
if [[ $prefix == */launch ]]; then loader_type=org.springframework.boot.loader.launch.LaunchedClassLoader; fi
sed -i "s/LOADER_TYPE/$loader_type/" Main.java
javac -Xlint:-options --release 8 -d BOOT-INF/classes Main.java
printf 'R' >BOOT-INF/classes/demo/value.bin
cp -r BOOT-INF WEB-INF
compare() {
    local launcher=$1 name=$2 layout=BOOT-INF ext=jar expected=0 actual=0
    if [[ $launcher == WarLauncher ]]; then layout=WEB-INF; ext=war; fi
    printf 'Main-Class:  %s/%s  \nStart-Class: %s\n' "$prefix" "$launcher" "$name" >manifest
    if [[ $launcher == PropertiesLauncher ]]; then
        printf 'Start-Class: ignored.Main\nMain-Class: %s/%s\n' "$prefix" "$launcher" >manifest
        printf 'loader.main=%s\nloader.args=configured\n' "$name" >loader.properties
    fi
    jar c0fm "app.$ext" manifest org META-INF "$layout"
    "$java" -jar "app.$ext" arg >reference 2>reference.err || expected=$?
    if [[ $name == demo.Main ]]; then
        [[ $expected == 0 ]]
        grep -Fxq initialized reference
        grep -Fxq 82 reference
        if [[ $launcher == PropertiesLauncher ]]; then grep -Fxq configured reference; fi
    else
        [[ $expected == 1 && ! -s reference ]]
        grep -Fq 'java.lang.ClassNotFoundException' reference.err
    fi
    "$cli" wasm --command --java-version "$version" "app.$ext" -o app.wasm
    mv "app.$ext" original
    if [[ $launcher == PropertiesLauncher ]]; then mv loader.properties original.properties; fi
    "$cli" run app.wasm -- arg >actual 2>actual.err || actual=$?
    diff -u reference actual
    diff -u reference.err actual.err
    [[ $actual == "$expected" ]]
    echo "PASS $launcher '$name' (Java $version)"
}
for launcher in JarLauncher WarLauncher PropertiesLauncher; do
    compare "$launcher" demo.Main
    compare "$launcher" demo/Main
done
compare JarLauncher demo..Main
compare JarLauncher ''
