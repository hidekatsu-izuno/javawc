#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/{WatchServiceProbe,WatchQueueProbe}.java
jar cfe "$work/app.jar" WatchServiceProbe -C "$work/classes" .
mkdir "$work/ref" "$work/out"
(cd "$work/ref" && timeout 30 "$java" -jar ../app.jar) >"$work/reference"
timeout 30 "$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
mkdir "$work/private"
ln -s ../private "$work/out/outside"
timeout 30 "$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" -- outside >"$work/denied"
grep -qx 'outside denied' "$work/denied"
echo "PASS WatchServiceProbe (Java $version)"
jar cfe "$work/queue.jar" WatchQueueProbe -C "$work/classes" .
(cd "$work/ref" && timeout 30 "$java" -jar ../queue.jar) >"$work/reference"
timeout 30 "$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/queue.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
echo "PASS WatchQueueProbe (Java $version)"
