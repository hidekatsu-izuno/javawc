#!/usr/bin/env bash
# Compare the public signatures emitted in virtual class resources with JDK 25.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Export.java" <<'JAVA'
public class Export {
    public static void main(String[] args) throws Exception {
        try (var in = sun.misc.Unsafe.class.getResourceAsStream("Unsafe.class")) {
            System.out.write(in.readAllBytes());
            System.out.flush();
        }
    }
}
JAVA
javac --release 11 "$work/Export.java"
jar cfe "$work/export.jar" Export -C "$work" Export.class
"$cli" run --java-version 25 "$work/export.jar" >"$work/Unsafe.class"
javap -public sun.misc.Unsafe | grep '^  public' | sort >"$work/reference"
javap -public "$work/Unsafe.class" | grep '^  public' | sort >"$work/actual"
diff -u "$work/reference" "$work/actual"
echo "PASS Unsafe public declarations (Java 25)"
