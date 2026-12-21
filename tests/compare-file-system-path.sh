#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/classes/META-INF/services" "$work/data"
printf 'ordinary text\n' >"$work/data/content.txt"
printf '%s\n' 'FileSystemPathProbe$First' 'FileSystemPathProbe$Second' 'FileSystemPathProbe$Fallback' >"$work/classes/META-INF/services/java.nio.file.spi.FileSystemProvider"
main=FileSystemPathProbe
if ((version >= 13)); then main=FileSystemPath13Probe; fi
javac --release "$version" -Xlint:-options -d "$work/classes" tests/fixtures/FileSystemsProbe.java tests/fixtures/FileSystemPathProbe.java
if ((version >= 13)); then
    javac --release "$version" -cp "$work/classes" -d "$work/classes" tests/fixtures/FileSystemPath13Probe.java
fi
jar cfe "$work/app.jar" "$main" -C "$work/classes" .
(cd "$work/data" && "$java" -jar ../app.jar) >"$work/expected"
"$cli" run --java-version "$version" --allow-dir "$work/data::." "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS $main (Java $version)"
