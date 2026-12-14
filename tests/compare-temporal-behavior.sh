#!/usr/bin/env bash
# Generate direct calls from the reference VM's public method inventory.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work" tests/fixtures/{Local,Zoned}InventoryProbe.java
for probe in LocalInventoryProbe ZonedInventoryProbe; do
    "$java" -cp "$work" "$probe"
done | LC_ALL=C sort | python3 tests/generate-temporal-calls.py >"$work/TemporalCalls.java"
javac --release "$version" -Xlint:-options -d "$work/classes" "$work/TemporalCalls.java"
jar cfe "$work/app.jar" TemporalCalls -C "$work/classes" .
"$java" -jar "$work/app.jar" >"$work/expected"
"$cli" run --java-version "$version" "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS $(wc -l <"$work/actual") temporal calls (Java $version)"
