#!/usr/bin/env bash
# A class-path subclass needs a qualified export from the boot module.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
settings=$("$java" -XshowSettings:properties -version 2>&1)
release=$(awk '/java.specification.version =/ {print $3}' <<<"$settings")
jdk=$(sed -n 's/^[[:space:]]*java.home = //p' <<<"$settings")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Probe.java" <<'JAVA'
import java.lang.ref.Cleaner;
abstract class Cleanup extends jdk.internal.ref.PhantomCleanable<Object> {
    Cleanup(Object target, Cleaner cleaner) { super(target, cleaner); }
}
public class Probe {
    public static void main(String[] args) throws Exception {
        try {
            Class<?> c = Class.forName("Cleanup", false, Probe.class.getClassLoader());
            System.out.println(c.getSuperclass().getName());
        } catch (IllegalAccessError error) {
            System.out.println(error.getMessage());
        }
    }
}
JAVA
grant=(--add-exports java.base/jdk.internal.ref=ALL-UNNAMED)
# --release excludes non-exported packages. Use the reference JDK itself.
"$jdk/bin/javac" "${grant[@]}" -d "$work/classes" "$work/Probe.java"
jar cfe "$work/source.jar" Probe -C "$work/classes" .
for mode in denied granted; do
    flags=()
    if [[ $mode == granted ]]; then flags=("${grant[@]}"); fi
    "$java" "${flags[@]}" -jar "$work/source.jar" >"$work/expected"
    "$cli" wasm --java-version "$release" "${flags[@]}" "$work/source.jar" -o "$work/app.wasm"
    "$cli" run "$work/app.wasm" >"$work/actual" || { cat "$work/actual"; exit 1; }
    for file in expected actual; do
        sed -E 's/unnamed module @0x[0-9a-f]+/unnamed module @0xID/g' "$work/$file" >"$work/$file.normalized"
    done
    diff -u "$work/expected.normalized" "$work/actual.normalized"
    echo "PASS UnnamedHierarchy ($mode, Java $release)"
done
