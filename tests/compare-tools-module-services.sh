#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{src/{example.provider/plugin,example.support/support},libs/{explicit,automatic,empty,missing},auto/META-INF/services,bogus/META-INF/services}
javac --release "$version" -d "$work/app" tests/fixtures/ToolsModuleServicesProbe.java
jar cfe "$work/app.jar" ToolsModuleServicesProbe -C "$work/app" .
cat >"$work/src/example.provider/module-info.java" <<'JAVA'
module example.provider {
    requires example.support;
    provides java.util.spi.ResourceBundleProvider with plugin.Sample;
}
JAVA
echo 'module example.support { exports support; }' >"$work/src/example.support/module-info.java"
echo 'package support; public class Message { public static String text() { return "provider called"; } }' >"$work/src/example.support/support/Message.java"
cat >"$work/src/example.provider/plugin/Sample.java" <<'JAVA'
package plugin;
public class Sample implements java.util.spi.ResourceBundleProvider {
    public java.util.ResourceBundle getBundle(String name, java.util.Locale locale) {
        System.out.println(support.Message.text());
        return null;
    }
}
JAVA
javac --release "$version" --module-source-path "$work/src" -m example.provider -d "$work/libs/exploded"
classes="$work/libs/exploded/example.provider"
echo plugin.Undeclared >"$work/bogus/META-INF/services/java.util.spi.ResourceBundleProvider"
jar cf "$work/libs/explicit/provider.jar" -C "$classes" . -C "$work/bogus" .
cp "$work/libs/explicit/provider.jar" "$work/libs/missing/"
jar cf "$work/libs/explicit/support.jar" -C "$work/libs/exploded/example.support" .
echo plugin.Sample >"$work/auto/META-INF/services/java.util.spi.ResourceBundleProvider"
jar cf "$work/libs/automatic/plugin.jar" -C "$classes" plugin -C "$work/auto" . -C "$work/libs/exploded/example.support" support
"$java" -jar "$work/app.jar" "$work/libs" >"$work/ref"
target/debug/javawc-cli run --java-version "$version" --allow-dir "$work/libs::/libs" "$work/app.jar" -- /libs >"$work/out"
diff -u "$work/ref" "$work/out"
echo "PASS ToolsModuleServicesProbe (Java $version)"
