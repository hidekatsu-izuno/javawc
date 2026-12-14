#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
main=BufferedReadProbe
sources=(tests/fixtures/BufferedReadProbe.java)
if ((version >= 11)); then
    main=BufferedTransferProbe
    sources+=(tests/fixtures/BufferedTransferProbe.java)
fi
javac --release "$version" -Xlint:-options -d "$work/classes" "${sources[@]}"
jar cfe "$work/app.jar" "$main" -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/expected"
"$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS $main (Java $version)"
