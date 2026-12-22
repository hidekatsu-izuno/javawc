#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/libs/empty" "$work/provider/META-INF/services"
javac --release 25 -d "$work/app" tests/fixtures/ToolsServicesProbe.java
jar cfe "$work/app.jar" ToolsServicesProbe -C "$work/app" .
cat >"$work/ToolTask.java" <<'JAVA'
public class ToolTask implements Runnable {
    public void run() { System.out.println("external provider"); }
}
JAVA
javac --release 25 -d "$work/provider" "$work/ToolTask.java"
echo ToolTask >"$work/provider/META-INF/services/java.lang.Runnable"
jar cf "$work/libs/plugin.jar" -C "$work/provider" .
java -jar "$work/app.jar" "$work/libs" >"$work/ref"
target/debug/javawc-cli run --java-version 25 --allow-dir "$work/libs::/libs" "$work/app.jar" -- /libs >"$work/out"
diff -u "$work/ref" "$work/out"
echo 'PASS ToolsServicesProbe'
