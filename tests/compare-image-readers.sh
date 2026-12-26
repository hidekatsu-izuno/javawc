#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${UNJW_CLI:-target/debug/unjw}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=ImageReaderRegionProbe
if [[ ${1:-} == --rendered ]]; then
    shift
    probe=ImageRenderedProbe
elif [[ ${1:-} == --destination-types ]]; then
    shift
    probe=ImageDestinationProbe
elif [[ ${1:-} == --sample-model ]]; then
    shift
    probe=ImageSampleModelProbe
elif [[ ${1:-} == --bmp-raster ]]; then
    shift
    probe=ImageBmpRasterProbe
elif [[ ${1:-} == --bmp-bands ]]; then
    shift
    probe=ImageBmpBandsProbe
elif [[ ${1:-} == --bmp-destination ]]; then
    shift
    probe=ImageBmpDestinationProbe
elif [[ ${1:-} == --codec-bands ]]; then
    shift
    probe=ImageCodecBandsProbe
elif [[ ${1:-} == --bands ]]; then
    shift
    probe=ImagePngReadBandsProbe
elif [[ ${1:-} == --wide-png ]]; then
    shift
    probe=ImagePngWideProbe
elif [[ ${1:-} == --gray-key ]]; then
    shift
    probe=ImageGrayKeyProbe
fi
if (( $# == 0 )); then set -- "${UNJW_REFERENCE_JAVA:-java}"; fi
javac --release 8 -Xlint:-options -d "$work/classes" "tests/fixtures/$probe.java"
jar cfe "$work/app.jar" "$probe" -C "$work/classes" .
if [[ $probe == ImageBmpRasterProbe ]]; then
    javac --release 8 -Xlint:-options -d "$work/generator" tests/fixtures/ImageBmpProfileWriter.java
fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    formats=(PNG BMP GIF)
    if (( version >= 9 )); then formats+=(TIFF); fi
    if [[ $probe == ImageCodecBandsProbe ]]; then
        formats=(gif wbmp)
        if (( version >= 9 )); then formats+=(tiff); fi
    fi
    if [[ $probe == ImageRenderedProbe ]]; then
        ref="$work/ref-$version"
        mkdir -p "$ref"
        formats=(png bmp gif wbmp jpeg)
        if (( version >= 9 )); then formats+=(tiff); fi
        (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" generate "${formats[@]}") >"$work/expected"
        "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- read "${formats[@]}" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        # Some JDK writers use backing storage coordinates on wrapped images.
        # Compare unjw with a dense copy of the same visible pixels instead.
        "$java" -Djava.awt.headless=true -jar "$work/app.jar" normalized "${formats[@]}" >"$work/expected"
        "$cli" run "$work/app.wasm" -- wrapped "${formats[@]}" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $version)"
        continue
    fi
    if [[ $probe == ImageDestinationProbe ]]; then
        ref="$work/ref-$version"
        mkdir -p "$ref"
        (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" "$version") >"$work/expected"
        "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- "$version" check >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $version)"
        continue
    fi
    if [[ $probe == ImageBmpRasterProbe ]]; then
        ref="$work/ref-$version"
        runtime="$work/wasm-$version"
        mkdir -p "$ref" "$runtime"
        (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar") >"$work/expected"
        "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
        "$cli" run --allow-dir "$runtime::." "$work/app.wasm" >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        (cd "$runtime"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" check) >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- check >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        "$java" -Djava.awt.headless=true -jar "$work/app.jar" bands >"$work/expected"
        "$cli" run "$work/app.wasm" -- bands >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        reference=$java
        if (( version == 8 )); then
            # Keep checking inputs that 8u514 accepts against that JDK.
            "$java" -Djava.awt.headless=true -jar "$work/app.jar" rle-basic >"$work/expected"
            "$cli" run "$work/app.wasm" -- rle-basic >"$work/actual"
            diff -u "$work/expected" "$work/actual"
            # The Java 8 guest also accepts newer BMP headers and RLE streams.
            reference=${UNJW_BMP_REFERENCE_JAVA:-$(dirname "$(readlink -f "$(command -v javac)")")/java}
        fi
        for test in rle extensions; do
            "$reference" -Djava.awt.headless=true -jar "$work/app.jar" "$test" >"$work/expected"
            "$cli" run "$work/app.wasm" -- "$test" >"$work/actual"
            diff -u "$work/expected" "$work/actual"
        done
        (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" embedded generate) >"$work/expected"
        "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- embedded >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        (cd "$ref"; "$java" -Djava.awt.headless=true -cp "$work/generator" ImageBmpProfileWriter)
        (cd "$ref"; "$java" -Djava.awt.headless=true -jar "$work/app.jar" profiles) >"$work/expected"
        "$cli" run --allow-dir "$ref::." "$work/app.wasm" -- profiles >"$work/actual"
        diff -u "$work/expected" "$work/actual"
        echo "PASS $probe (Java $version, RLE4, RLE8, embedded PNG and JPEG, V5 profiles)"
        continue
    fi
    reference_args=("${formats[@]}")
    if [[ $probe == ImageBmpBandsProbe ]]; then
        reference_args=()
        formats=(strict)
    elif [[ $probe == ImageBmpDestinationProbe ]]; then
        # The JDK BMP reader can corrupt unlike rasters. Compare unjw
        # against an ordinary JDK decode followed by BufferedImage.setRGB.
        reference_args=(converted)
    fi
    "$java" -Djava.awt.headless=true -jar "$work/app.jar" "${reference_args[@]}" >"$work/expected"
    "$cli" wasm --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" -- "${formats[@]}" >"$work/actual"
    if [[ $probe == ImagePngWideProbe ]]; then
        # Raster rows include all parent samples. Report the first
        # differing component per case instead of printing the entire raster.
        paste "$work/expected" "$work/actual" | awk -F '\t' '
            $1 != $2 {
                n = split($1, expected, " ")
                m = split($2, actual, " ")
                for (i = 1; i <= n || i <= m; i++) {
                    if (expected[i] != actual[i]) {
                        print expected[1], "sample", i-2, "expected", expected[i], "actual", actual[i]
                        break
                    }
                }
                failed = 1
            }
            END { exit (failed || NR != 194) }'
    else
        diff -u "$work/expected" "$work/actual"
    fi
    echo "PASS $probe (Java $version)"
done
