#!/usr/bin/env bash
# Linux peak RSS measurement for a single external JAR with overlapping views.
set -euo pipefail
cd "$(dirname "$0")/.."
manifest="$PWD/Cargo.toml"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
python3 - <<'PY'
import zipfile
with zipfile.ZipFile("app.jar", "w") as app:
    app.writestr("META-INF/MANIFEST.MF",
                 "Main-Class: org.springframework.boot.loader.launch.PropertiesLauncher\n"
                 "Start-Class: Probe\n")
    app.writestr("BOOT-INF/classes/", "")
    app.writestr("loader.properties", "loader.path=tools.jar!/probe,tools.jar!/lib,tools.jar\n")
with zipfile.ZipFile("lib.jar", "w") as lib:
    lib.writestr("data.bin", bytes(48 * 1024**2))
with zipfile.ZipFile("tools.jar", "w") as jar:
    jar.writestr("probe/", "")
    jar.writestr("lib/", "")
    jar.write("lib.jar", "lib/inner.jar")
PY
JAVAWC_MEASURE_ARCHIVE="$PWD/app.jar" \
    cargo test --manifest-path "$manifest" --offline --locked --lib measure_archive_index -- --ignored --nocapture
