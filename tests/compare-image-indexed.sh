#!/usr/bin/env bash
# Hand-build indexed files so the JDK and guest see the same palette order,
# duplicate colors, transparent entries and bit-packed row padding.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/input"
(cd "$work/input" && python3 - <<'PY'
import struct
import zlib
from pathlib import Path

def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

w, h = 13, 7
for bits in range(1, 9):
    # A clear code before each pixel keeps the code width constant.
    depth = max(bits, 2)
    count = 1 << bits
    codes = []
    for i in range(w*h):
        codes.extend([1 << depth, i % count])
    codes.append((1 << depth) + 1)
    stream = sum(c << (i*(depth+1)) for i,c in enumerate(codes))
    block = stream.to_bytes((len(codes)*(depth+1)+7)//8, "little")
    table = b"".join(bytes(((i*29+7)%256, i, 255-i)) for i in range(count))
    for local in (False, True):
        flags = 0x80 | (bits - 1)
        gif = b"GIF89a" + struct.pack("<HHBBB", w, h, 0 if local else flags, 0, 0)
        if local:
            gif += b"\x21\xf9\x04\x01\0\0" + bytes([count-1, 0])
        else:
            gif += table
        gif += b"," + struct.pack("<HHHHB", 0, 0, w, h, flags if local else 0)
        if local:
            gif += table
        gif += bytes([depth, len(block)]) + block + b"\0;"
        Path(("local" if local else "global")+str(bits)+".gif").write_bytes(gif)

for bits in (1, 2, 4, 8):
    for label in ("full", "short", "alpha", "mask"):
        count = (1 << bits) if label == "full" else {1: 2, 2: 3, 4: 11, 8: 25}[bits]
        colors = [bytes(((17*i+1)%256, (31*i+131)%256, (5*i+77)%256)) for i in range(count)]
        if count > 2:
            colors[2] = colors[0]
        rows = []
        for y in range(h):
            row = bytearray((w * bits + 7) // 8)
            for x in range(w):
                row[x*bits//8] |= ((x + y*7) % count) << (8 - bits - x*bits%8)
            rows.append(bytes(row))
        path = label + str(bits)
        png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, bits, 3, 0, 0, 0))
        png += chunk(b"PLTE", b"".join(colors))
        if label in ("alpha", "mask"):
            png += chunk(b"tRNS", bytes([97 if label == "alpha" else 255, 0]))
        png += chunk(b"IDAT", zlib.compress(b"".join(b"\0"+r for r in rows))) + chunk(b"IEND", b"")
        Path(path+".png").write_bytes(png)
        if label == "alpha":
            # Use the same samples in all seven Adam7 passes, with each
            # reduced row padded independently to the next byte boundary.
            data = bytearray()
            for x0,y0,dx,dy in ((0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),
                                (0,2,2,4),(1,0,2,2),(0,1,1,2)):
                xs = range(x0,w,dx)
                for y in range(y0,h,dy):
                    row = bytearray((len(xs)*bits+7)//8)
                    for j,x in enumerate(xs):
                        row[j*bits//8] |= ((x + y*7) % count) << (8 - bits - j*bits%8)
                    data.extend(b"\0" + row)
            interlaced = png[:8] + chunk(b"IHDR", struct.pack(">IIBBBBB", w,h,bits,3,0,0,1))
            interlaced += chunk(b"PLTE", b"".join(colors)) + chunk(b"tRNS", bytes([97,0]))
            interlaced += chunk(b"IDAT", zlib.compress(data)) + chunk(b"IEND", b"")
            Path("adam"+str(bits)+".png").write_bytes(interlaced)
        if label == "full":
            cmap = b"".join(struct.pack("<H", c[k]*257) for k in range(3) for c in colors)
            pixels = b"".join(rows)
            off = 8+2+10*12+4
            fields = [(256,4,w),(257,4,h),(258,3,bits),(259,3,1),(262,3,3),
                      (273,4,off+len(cmap)),(277,3,1),(278,4,h),(279,4,len(pixels))]
            tif = b"II" + struct.pack("<HIH",42,8,10)
            tif += b"".join(struct.pack("<HHII", tag,kind,1,value) for tag,kind,value in fields)
            tif += struct.pack("<HHIII", 320,3,count*3,off,0) + cmap + pixels
            Path(path+".tif").write_bytes(tif)
        if bits != 2 and label in ("full", "short"):
            palette = b"".join(rgb[::-1]+b"\0" for rgb in colors)
            pixels = b"".join(r + bytes(-len(r) % 4) for r in reversed(rows))
            off = 54+len(palette)
            bmp = struct.pack("<2sIII", b"BM", off+len(pixels), 0, off)
            bmp += struct.pack("<IiiHHIIIIII", 40, w, h, 1, bits, 0, len(pixels), 0, 0, count, 0)
            Path(path+".bmp").write_bytes(bmp+palette+pixels)
PY
)
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/ImageIndexedProbe.java
jar cfe "$work/app.jar" ImageIndexedProbe -C "$work/classes" .
force_repeat=false
if [[ ${1:-} == --repeat ]]; then force_repeat=true; shift; fi
formats=()
if [[ ${1:-} == --gif || ${1:-} == --tiff ]]; then formats=("${1#--}"); shift; fi
if [[ ${1:-} == --bmp-band ]]; then formats=(bmpBand); shift; fi
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    mkdir "$work/guest-$version"
    cp "$work/input/"* "$work/guest-$version/"
    mkdir "$work/ref-$version"
    cp "$work/input/"* "$work/ref-$version/"
    if [[ ${formats[0]:-} == tiff ]] && (( version < 9 )); then continue; fi
    (cd "$work/ref-$version"; "$java" -Djava.awt.headless=true -jar ../app.jar "${formats[@]}") >"$work/expected"
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$work/app.wasm"
    "$cli" run --allow-dir "$work/guest-$version::." "$work/app.wasm" -- "${formats[@]}" >"$work/actual"
    if [[ ${formats[0]:-} == bmpBand ]]; then
        echo "BMP setSourceBands([0]) Java $version (OpenJDK / javawc)"
        paste "$work/expected" "$work/actual"
        continue
    fi
    diff -u "$work/expected" "$work/actual"
    # JDK 8 returns all zero samples on a second, partial BMP read.
    # --repeat reproduces that discrepancy on the reference JVM as well.
    mode=(check "${formats[@]}")
    if (( version > 8 )) || $force_repeat; then mode+=(repeat); fi
    (cd "$work/guest-$version"; "$java" -Djava.awt.headless=true -jar ../app.jar "${mode[@]}") >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    "$cli" run --allow-dir "$work/ref-$version::." "$work/app.wasm" -- check repeat "${formats[@]}" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ImageIndexedProbe ${formats[0]:-png+bmp} (Java $version)"
done
