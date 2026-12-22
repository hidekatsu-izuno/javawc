#!/usr/bin/env bash
# Compare Boot directory roots and nested multi-release JARs in both layouts.
set -euo pipefail
loader=$(realpath "${1:?supply the path to spring-boot-loader.jar}")
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
reference=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$reference" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
measure=()
mode=${2:-}
view=()
if [[ $mode == --jar-view ]]; then
    view=(-Djdk.util.jar.version=17)
elif [[ $mode == --base-view ]]; then
    view=(-Djdk.util.jar.enableMultiRelease=false)
fi
if [[ $mode == --payload || $mode == --split-payload ]]; then
    measure=(/usr/bin/time -f 'compile peak RSS %M KiB')
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [[ $mode == --signed ]]; then
    keytool -genkeypair -alias test -keyalg RSA -dname CN=BootVersionedProbe \
        -keystore "$work/test.p12" -storepass changeit -validity 1 >/dev/null
fi
mkdir -p "$work/launcher" "$work/app"
(cd "$work/launcher" && jar xf "$loader")
echo 'Multi-Release: true' >"$work/multi.mf"
for key in a b; do
    for release in 0 17 21 25; do
        dir="$work/$key"
        if (( release )); then dir="$dir/META-INF/versions/$release"; fi
        mkdir -p "$dir/shared"
        echo "public class Choice { public static String value() { return \"$key$release\"; } }" >"$work/Choice.java"
        javac --release 17 -d "$dir" "$work/Choice.java"
        echo "$key$release" >"$dir/choice.txt"
        if (( release )); then
            mkdir -p "$dir/extra"
            echo "$release$key" >"$dir/only.txt"
        fi
    done
    mkdir -p "$work/$key/META-INF/versions/8"
    echo "base-$key" >"$work/$key/fallback.txt"
    echo "overlay-$key" >"$work/$key/META-INF/versions/8/fallback.txt"
    # Without a file in release 19, Boot ignores the entire release.
    mkdir -p "$work/$key/META-INF/versions/19/emptyOnly"
    # Boot checks for the presence of the header in a nested library.
    if [[ $key == b ]]; then echo 'Multi-Release: false' >"$work/multi.mf"; fi
    jar cfm "$work/$key.jar" "$work/multi.mf" -C "$work/$key" .
done
if (( ${#measure[@]} )); then
    # Keep each entry small to isolate memory used for nested archives.
    python3 - "$work/b.jar" <<'PYTHON'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'a') as jar:
    jar.comment = b"bootLibraryComment7519"
    for i in range(192):
        jar.writestr(f"bulk/{i}.bin", bytes([i]) * (256 * 1024))
PYTHON
fi
# Same physical version tree with no Multi-Release attribute.
jar cf "$work/plain.jar" -C "$work/a" .
javac --release 17 -cp "$work/a.jar" -d "$work/app" tests/fixtures/boot/BootVersionedProbe.java
cp -r "$work/a/." "$work/app/"
# Reverse the directory order relative to the dependency JARs.
compare() {
    local ext=$1 path=$2 launcher=$3
    local root="$work/$ext" archive="$work/app.$ext"
    mkdir -p "$root/$path/lib"
    cp -r "$work/launcher/." "$root/"
    cp -r "$work/app" "$root/$path/classes"
    cp "$work/a.jar" "$work/b.jar" "$work/plain.jar" "$root/$path/lib/"
    local outer=true
    if [[ $ext == war ]]; then outer=false; fi
    cat >"$work/manifest" <<MANIFEST
Main-Class: org.springframework.boot.loader.launch.$launcher
Start-Class: BootVersionedProbe
Multi-Release: $outer
MANIFEST
    local entries=("$path/classes" "$path/lib/b.jar" "$path/lib/a.jar")
    if [[ $ext == war ]]; then entries=("$path/lib/b.jar" "$path/classes" "$path/lib/a.jar"); fi
    entries+=("$path/lib/plain.jar")
    (cd "$root" && jar c0fm "$archive" "$work/manifest" org META-INF "${entries[@]}")
    if [[ $mode == --signed ]]; then
        jarsigner -keystore "$work/test.p12" -storepass changeit "$archive" test >/dev/null
    fi
    "$reference" "${view[@]}" -jar "$archive" "$path" >"$work/expected"
    if (( ${#measure[@]} )); then
        [[ $(grep -c '^bulk .* 262144 ' "$work/expected") == 3 ]]
    fi
    local flags=()
    if [[ $mode == --split-payload ]]; then
        flags=(--split-jar vendor=b.jar --split-report "$archive.json")
    fi
    "${measure[@]}" "$cli" wasm --command --java-version "$version" "${view[@]}" "$archive" "${flags[@]}" -o "$archive.wasm"
    if [[ $mode == --split-payload ]]; then
        python3 - "$archive" "$path" <<'PYTHON'
import hashlib, json, pathlib, sys
base, layout = sys.argv[1:]
part, = json.loads(pathlib.Path(base + ".json").read_bytes())["modules"]
lib = pathlib.Path(base + ".libs/vendor.wasm").read_bytes()
main = pathlib.Path(base + ".wasm").read_bytes()
assert part["sources"][0]["path"] == layout + "/lib/b.jar", part
assert part["sha256"] == hashlib.sha256(lib).hexdigest()
assert part["resource_blocks"] >= 192
assert b"bootLibraryComment7519" in lib and b"bootLibraryComment7519" not in main
print("vendor blocks", part["resource_blocks"])
PYTHON
    fi
    mv "$archive" "$archive.removed"
    "$cli" run "$archive.wasm" -- "$path" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    if [[ $mode == --signed ]]; then
        # Modify only the nested ZIP comment and update the outer CRC.
        # Both ZIPs remain valid, but the signed manifest must reject the change.
        python3 - "$archive" "$path/lib/b.jar" <<'PYTHON'
import sys, zipfile
archive, name = sys.argv[1:]
with zipfile.ZipFile(archive + ".removed") as source, zipfile.ZipFile(archive, "w") as target:
    for entry in source.infolist():
        data = source.read(entry)
        if entry.filename == name:
            assert data.endswith(b"\x00\x00")
            data = data[:-2] + b"\x01\x00x"
        target.writestr(entry, data)
PYTHON
        if "$cli" wasm --command --java-version "$version" "${view[@]}" "$archive" -o "$work/invalid.wasm" >"$work/log" 2>&1; then
            echo "Accepted a modified signed nested library" >&2
            exit 1
        fi
        grep -Fq "JAR signature verification failed for $path/lib/b.jar" "$work/log" || { cat "$work/log"; exit 1; }
    fi
    echo "PASS BootVersionedProbe ($launcher, Java $version)"
}
compare jar BOOT-INF JarLauncher
compare war WEB-INF WarLauncher
