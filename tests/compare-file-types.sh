#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/ProbeContentType.java
mkdir -p "$work/classes/META-INF/services"
printf '%s\n' 'ProbeContentType$First' 'ProbeContentType$Second' >"$work/classes/META-INF/services/java.nio.file.spi.FileTypeDetector"
jar cfe "$work/app.jar" ProbeContentType -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/reference"
"$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
if [[ $(uname -s) == Linux ]]; then
    mkdir -p "$work/root/nested.dir"
    printf '\211PNG\r\n\032\n' >"$work/root/nested.dir/picture"
    printf '%%PDF-1.5' >"$work/root/pdf"
    printf '<html><head></head></html>' >"$work/root/markup"
    printf 'GIF89a' >"$work/root/image"
    printf '\377\330\377' >"$work/root/jpeg"
    printf 'PK\003\004' >"$work/root/archive"
    printf '\312\376\272\276' >"$work/root/compiled"
    printf '\0\1\2\3' >"$work/root/binary"
    printf 'こんにちは' >"$work/root/text"
    touch "$work/root/empty" "$work/root/empty.txt"
    for suffix in txt custom javawc_probe_unregistered; do
        cp "$work/root/nested.dir/picture" "$work/root/picture.$suffix"
    done
    ln -s nested.dir/picture "$work/root/link"
    ln -s missing "$work/root/dangling"
    paths=(nested.dir nested.dir/picture picture.txt picture.custom picture.javawc_probe_unregistered
           pdf markup image jpeg archive compiled binary text empty empty.txt link dangling missing)
    (cd "$work/root" && "$java" -jar ../app.jar "${paths[@]}") >"$work/reference"
    "$cli" run --java-version "$version" --allow-dir "$work/root::." "$work/app.jar" -- "${paths[@]}" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    # Missing mounts, escaping symlinks and pipes must not be read.
    cp "$work/root/pdf" "$work/private"
    ln -s ../private "$work/root/outside"
    mkfifo "$work/root/pipe"
    timeout 60 "$cli" run --java-version "$version" --allow-dir "$work/root::." "$work/app.jar" -- outside pipe >"$work/actual"
    printf 'outside=null\npipe=null\n' | diff -u - "$work/actual"
    "$cli" run --java-version "$version" "$work/app.jar" -- "$work/private" >"$work/actual"
    grep -Fxq "$work/private=null" "$work/actual"
fi
echo "PASS ProbeContentType (Java $version)"
