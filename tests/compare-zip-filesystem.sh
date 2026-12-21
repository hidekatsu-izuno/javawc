#!/usr/bin/env bash
# Compare local ZipFS behavior and separately test javawc's mount restrictions.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/data" "$work/source/dir/nested"
printf 'Hello ZIP' > "$work/source/dir/hello world"
printf extra > "$work/source/dir/more.txt"
printf data > "$work/source/dir/nested/one"
printf invalid > "$work/data/invalid.txt"
printf invalid > "$work/data/invalid.zip"
jar cfM "$work/data/sample files.zip" -C "$work/source" dir
# Replace the equal-length ASCII name in both headers without setting EFS.
(cd "$work/data" && python3 - <<'PYZIP'
from pathlib import Path
import zipfile

legacy = Path("legacy.zip")
with zipfile.ZipFile(legacy, "w") as z:
    z.writestr("abcdef.txt", b'Z')
legacy.write_bytes(legacy.read_bytes().replace(b"abcdef.txt", "日本語.txt".encode("cp932")))

with zipfile.ZipFile("versions.jar", "w") as z:
    z.writestr("META-INF/MANIFEST.MF", "Manifest-Version: 1.0\r\nMulti-Release: true\r\n\r\n")
    z.writestr("x", bytes([8]))
    z.writestr("META-INF/versions/9/d/y", bytes([9]))
    z.writestr("META-INF/versions/9/d/a b#%.txt", bytes([42]))
    z.writestr("META-INF/versions/8/legacy", bytes([8]))
    z.writestr("META-INF/versions/9/empty/", b"")
    z.writestr("META-INF/versions/9/META-INF/info", bytes([9]))
    z.writestr("META-INF/versions/09/alternate", bytes([19]))
    z.writestr("META-INF/versions/010/first", bytes([10]))
    z.writestr("META-INF/versions/10/second", bytes([20]))
    for version in [9, 11, 17, 21, 25, 32]:
        z.writestr("META-INF/versions/%d/x" % version, bytes([version]))
with zipfile.ZipFile("modes.zip", "w") as z:
    for name, system, mode in [("unix", 3, 0o100751), ("empty", 3, 0o100000),
                               ("dos", 0, 0o100777), ("dir/file", 3, 0o100640)]:
        info = zipfile.ZipInfo(name)
        info.create_system = system
        info.external_attr = mode << 16
        z.writestr(info, b"x")
PYZIP
)
cp "$work/data/sample files.zip" "$work/original.zip"
cp "$work/data/versions.jar" "$work/original.jar"
for archive in plain.zip 'literal%20.zip' 'hash#name.zip'; do
    cp "$work/original.zip" "$work/data/$archive"
done
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
probes=(
    ZipCreateProbe ZipUpdateProbe ZipWriteProbe ZipSpoolProbe ZipOpenOptionsProbe ZipCopyProbe ZipTimeProbe ZipAccessModeProbe ZipInitialModeProbe ZipPrincipalProbe ZipPrincipalListingProbe ZipCompressionOptionProbe ZipPosixProbe ZipPermissionsProbe ZipReleaseProbe
    ZipEncodingProbe ZipEncodingWriteProbe ZipFileSystemProbe ZipDirectoryProbe ZipAttributesProbe
    ZipPathErrorsProbe ZipStoreProbe ZipUriRoundTripProbe ZipReadOnlyProbe
)
if [[ -n ${ZIP_PROBE:-} ]]; then probes=("$ZIP_PROBE"); fi
for main in "${probes[@]}"; do
    mkdir "$work/$main"
    javac --release 8 -Xlint:-options -d "$work/$main" "tests/fixtures/$main.java"
    jar cfe "$work/app.jar" "$main" -C "$work/$main" .
    for java in "$@"; do
        version=$("$java" -XshowSettings:properties -version 2>&1 |
            awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
        opts=()
        if (( version == 8 )); then opts+=(-Dprobe.reference8=true); fi
        reference=$java
        if [[ ( $main == ZipUriRoundTripProbe || $main == ZipOpenOptionsProbe || $main == ZipSpoolProbe ) && $version == 8 ]]; then
            # Compare with the modular JDK used for javac --release.
            # OpenJDK 8 double-escapes the archive name and rejects READ with WRITE or APPEND.
            reference="$(dirname "$(command -v javac)")/java"
        fi
        if [[ $main != ZipReadOnlyProbe && $main != ZipPrincipalListingProbe ]]; then
            (cd "$work/data" && "$reference" "${opts[@]}" -jar ../app.jar) > "$work/expected"
        else
            : > "$work/expected"
        fi
        runner=()
        if [[ $main == ZipSpoolProbe && $(uname -s) == Linux ]]; then
            runner=(python3 tests/fixtures/check_zip_spool.py "$work/data")
        fi
        "${runner[@]}" "${JAVAWC_CLI:-target/debug/javawc-cli}" run --java-version "$version" --allow-dir "$work/data::." "$work/app.jar" > "$work/actual"
        diff -u "$work/expected" "$work/actual"
        cmp "$work/original.zip" "$work/data/sample files.zip"
        cmp "$work/original.jar" "$work/data/versions.jar"
        echo "PASS $main Java $version"
    done
done
