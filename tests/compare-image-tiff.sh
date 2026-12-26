#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${UNJW_CLI:-target/debug/unjw}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
reduced=false
if [[ ${1:-} == --reduced ]]; then reduced=true; shift; fi
if (( $# == 0 )); then set -- "${UNJW_REFERENCE_JAVA:-java}"; fi
probe=ImageIoTiffProbe
javac --release 11 -d "$work/bands" tests/fixtures/ImageTiff{Bands,Destination,Gray,Lazy,Palette}Probe.java
jar cfe "$work/lazy.jar" ImageTiffLazyProbe -C "$work/bands" ImageTiffLazyProbe.class
jar cfe "$work/dest.jar" ImageTiffDestinationProbe -C "$work/bands" ImageTiffDestinationProbe.class
jar cfe "$work/palette.jar" ImageTiffPaletteProbe -C "$work/bands" ImageTiffPaletteProbe.class
jar cfe "$work/gray.jar" ImageTiffGrayProbe -C "$work/bands" ImageTiffGrayProbe.class
jar cfe "$work/bands.jar" ImageTiffBandsProbe -C "$work/bands" ImageTiffBandsProbe.class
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
    if $reduced; then
        "$cli" wasm --java-version "$version" "$work/bands.jar" -o "$work/bands.wasm"
        "$cli" run --allow-dir "$runtime::." "$work/bands.wasm" -- reduced-write
        python3 - "$runtime" <<'PYTIFF'
import pathlib, struct, sys
pairs = 0
for path in pathlib.Path(sys.argv[1]).glob("reduced-*.tif"):
    _, kind, order, *_ = path.stem.split("-")
    if len(order) != 2:
        continue
    data = path.read_bytes()
    assert data[:4] == b"II*\x00", path
    start, = struct.unpack_from("<I", data, 4)
    count, = struct.unpack_from("<H", data, start)
    tags = {tag: (ty, n, value) for tag, ty, n, value in
            struct.iter_unpack("<HHII", data[start+2:start+2+12*count])}
    assert tags[258] == (3, 2, 0x00080008) and tags[277] == (3, 1, 2), path
    assert tags[262] == (3, 1, 1), path
    extra = 0 if order[1] != "3" else (1 if kind in ("3", "7") else 2)
    assert tags[338] == (3, 1, extra), path
    pairs += 1
assert pairs == 30, pairs
print("PASS TIFF two-band tags", pairs)
PYTIFF
        (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/bands.jar" reduced-check)
        continue
    fi
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/$probe.jar") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/$probe.jar" -o "$work/app.wasm"
    "$cli" run --allow-dir "$runtime::." "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    "$java" -Djava.awt.headless=true -jar "$work/$probe.jar" "$runtime/image1.tif" "$runtime/image2.tif" >"$work/expected"
    "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- image1.tif image2.tif >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    encodings=(PackBits Deflate LZW TileRaw TilePackBits TileDeflate TileLZW Palette1 Palette2 TilePalette4 TilePalette8 Tables TileTables)
    (cd "$ref"; "$java" -Djava.awt.headless=true -cp "$work/reference" TiffStripWriter "${encodings[@]}")
    files=("${encodings[@]/%/.tif}")
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/$probe.jar" "${files[@]}") >"$work/expected"
    "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- "${files[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    lazy=(Deflate.tif TileDeflate.tif TilePalette4.tif TileTables.tif Damaged.tif)
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/lazy.jar" "${lazy[@]}") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/lazy.jar" -o "$work/lazy.wasm"
    "$cli" run --allow-dir "$ref::." "$work/lazy.wasm" -- "${lazy[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageTiffLazyProbe (Java $version)"
    modes=(Raw LZW ZLib Deflate PackBits TileRaw TileLZW TileZLib TileDeflate TilePackBits JPEG TileJPEG Shared TileShared RLE T4 T6 TileRLE TileT4 TileT6)
    mkdir "$ref/write" "$runtime/write"
    (cd "$ref/write"; "$java" -Djava.awt.headless=true -jar "$work/writer.jar" "${modes[@]}") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/writer.jar" -o "$work/writer.wasm"
    "$cli" run --allow-dir "$runtime/write::." "$work/writer.wasm" -- "${modes[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    for dir in "$ref" "$runtime"; do
        (cd "$dir/write"; "$java" -Djava.awt.headless=true -cp "$work/reference" TiffOutputCheck "${modes[@]}") >"$dir/checked"
    done
    diff -u "$ref/checked" "$runtime/checked"
    (cd "$ref/write"; "$java" -Djava.awt.headless=true -jar "$work/writer.jar" ReadJPEG ReadTileJPEG ReadShared ReadTileShared ReadRLE ReadT4 ReadT6 ReadTileRLE ReadTileT4 ReadTileT6) >"$work/expected"
    "$cli" run --allow-dir "$ref/write::." "$work/writer.wasm" -- ReadJPEG ReadTileJPEG ReadShared ReadTileShared ReadRLE ReadT4 ReadT6 ReadTileRLE ReadTileT4 ReadTileT6 >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageTiffWriterProbe (Java $version)"
    echo "PASS $probe (Java $version)"
    for suite in bands gray; do
        (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/$suite.jar") >"$work/expected"
        "$cli" compile --java-version "$version" "$work/$suite.jar" -o "$work/$suite.wasm"
        "$cli" run --allow-dir "$runtime::." "$work/$suite.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/$suite.jar" check) >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        "$cli" run --allow-dir "$ref::." "$work/$suite.wasm" -- check >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        if [[ $suite == bands ]]; then
            "$cli" run --allow-dir "$runtime::." "$work/bands.wasm" -- reduced-write
            (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/bands.jar" reduced-check)
        fi
        echo "PASS ImageTiff${suite^}Probe (Java $version)"
    done
    palettes=({,Tile}Ramp{2,4,8} {,Tile}Palette{1,2,4,8})
    files=("${palettes[@]/%/.tif}")
    (cd "$ref"; "$java" -Djava.awt.headless=true -cp "$work/reference" TiffStripWriter "${palettes[@]}")
    for file in "${files[@]}"; do cp "$ref/$file" "$runtime/$file"; done
    "$cli" compile --java-version "$version" "$work/palette.jar" -o "$work/palette.wasm"
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/palette.jar" "${files[@]}") >"$work/expected"
    "$cli" run --allow-dir "$runtime::." "$work/palette.wasm" -- "${files[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    copies=("${files[@]/#/copy-}")
    (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/palette.jar" "${copies[@]}") >"$work/expected"
    "$cli" run --allow-dir "$ref::." "$work/palette.wasm" -- "${copies[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageTiffPaletteProbe (Java $version)"
    inputs=(type2-0123.tif type3-0123.tif type3-0123-tile.tif type3-3012.tif
            Palette1.tif Palette2.tif TilePalette4.tif TilePalette8.tif)
    (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/dest.jar" "${inputs[@]}") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/dest.jar" -o "$work/dest.wasm"
    "$cli" run --allow-dir "$ref::." "$work/dest.wasm" -- "${inputs[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageTiffDestinationProbe (Java $version)"
done
