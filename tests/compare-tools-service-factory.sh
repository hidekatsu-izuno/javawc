#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{src/plugin,libs/{factory,automatic,null,throw},auto/META-INF/services}
javac --release "$version" -d "$work/app" tests/fixtures/ToolsServiceFactoryProbe.java
jar cfe "$work/app.jar" ToolsServiceFactoryProbe -C "$work/app" .
cat >"$work/src/plugin/Sample.java" <<'JAVA'
package plugin;
public class Sample implements java.util.spi.ResourceBundleProvider {
    public static Sample provider() { throw new AssertionError("automatic module called factory"); }
    public java.util.ResourceBundle getBundle(String name, java.util.Locale locale) { return null; }
}
JAVA
for mode in factory null throw; do
    case "$mode" in
        factory) action='return new Sample();' ;;
        null) action='return null;' ;;
        throw) action='throw new IllegalStateException("failure");' ;;
    esac
    echo 'module example.factory { provides java.util.spi.ResourceBundleProvider with plugin.Factory; }' >"$work/src/module-info.java"
    cat >"$work/src/plugin/Factory.java" <<JAVA
package plugin;
public class Factory {
    private Factory() {}
    static { System.out.println("initialized"); }
    public static Sample provider(int ignored) { throw new AssertionError(); }
    public static java.util.spi.ResourceBundleProvider provider() {
        System.out.println("factory called");
        $action
    }
}
JAVA
    javac --release "$version" -d "$work/classes" "$work/src/module-info.java" "$work/src/plugin/"*.java
    jar cf "$work/libs/$mode/provider.jar" -C "$work/classes" .
done
echo plugin.Sample >"$work/auto/META-INF/services/java.util.spi.ResourceBundleProvider"
jar cf "$work/libs/automatic/auto.jar" -C "$work/classes" plugin/Sample.class -C "$work/auto" .
"$java" -jar "$work/app.jar" "$work/libs" >"$work/ref"
target/debug/javawc-cli run --java-version "$version" --allow-dir "$work/libs::/libs" "$work/app.jar" -- /libs >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS ToolsServiceFactoryProbe (Java $version)"
