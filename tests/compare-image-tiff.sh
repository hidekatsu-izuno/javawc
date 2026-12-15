#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probe=ImageIoTiffProbe
javac --release 11 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
javac --release 11 -d "$work/reference" tests/fixtures/{TiffStripWriter,TiffOutputCheck}.java
javac --release 11 -d "$work/writer" tests/fixtures/ImageTiffWriterProbe.java
jar cfe "$work/writer.jar" ImageTiffWriterProbe -C "$work/writer" .
jar cfe "$work/$probe.jar" "$probe" -C "$work/classes" .
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    ref="$work/ref-$version"
    runtime="$work/wasm-$version"
    mkdir -p "$ref" "$runtime"
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/$probe.jar") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/$probe.jar" -o "$work/app.wasm"
    "$cli" run --dir "$runtime::." "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    "$java" -Djava.awt.headless=true -jar "$work/$probe.jar" "$runtime/image1.tif" "$runtime/image2.tif" >"$work/expected"
    "$cli" run --dir "$ref::." "$work/app.wasm" -- image1.tif image2.tif >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    encodings=(PackBits Deflate LZW TileRaw TilePackBits TileDeflate TileLZW Palette1 Palette2 TilePalette4 TilePalette8 Tables TileTables)
    (cd "$ref"; "$java" -Djava.awt.headless=true -cp "$work/reference" TiffStripWriter "${encodings[@]}")
    files=("${encodings[@]/%/.tif}")
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/$probe.jar" "${files[@]}") >"$work/expected"
    "$cli" run --dir "$ref::." "$work/app.wasm" -- "${files[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    modes=(Raw LZW ZLib Deflate PackBits TileRaw TileLZW TileZLib TileDeflate TilePackBits JPEG TileJPEG Shared TileShared RLE T4 T6 TileRLE TileT4 TileT6)
    mkdir "$ref/write" "$runtime/write"
    (cd "$ref/write"; "$java" -Djava.awt.headless=true -jar "$work/writer.jar" "${modes[@]}") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/writer.jar" -o "$work/writer.wasm"
    "$cli" run --dir "$runtime/write::." "$work/writer.wasm" -- "${modes[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    for dir in "$ref" "$runtime"; do
        (cd "$dir/write"; "$java" -Djava.awt.headless=true -cp "$work/reference" TiffOutputCheck "${modes[@]}") >"$dir/checked"
    done
    diff -u "$ref/checked" "$runtime/checked"
    (cd "$ref/write"; "$java" -Djava.awt.headless=true -jar "$work/writer.jar" ReadJPEG ReadTileJPEG ReadShared ReadTileShared ReadRLE ReadT4 ReadT6 ReadTileRLE ReadTileT4 ReadTileT6) >"$work/expected"
    "$cli" run --dir "$ref/write::." "$work/writer.wasm" -- ReadJPEG ReadTileJPEG ReadShared ReadTileShared ReadRLE ReadT4 ReadT6 ReadTileRLE ReadTileT4 ReadTileT6 >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageTiffWriterProbe (Java $version)"
    echo "PASS $probe (Java $version)"
done
