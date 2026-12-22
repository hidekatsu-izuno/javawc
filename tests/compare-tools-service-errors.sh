#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work"/{src/plugin,libs/{missing,cycle,hidden,exported,exploded}}
cat >"$work/ServiceErrors.java" <<'JAVA'
import java.lang.module.*;
import java.nio.file.Path;
import java.util.List;
import java.util.spi.ResourceBundleProvider;
import javax.tools.*;
public class ServiceErrors {
    public static void main(String[] args) throws Exception {
        var tool = ToolProvider.getSystemJavaCompiler();
        try (var manager = tool.getStandardFileManager(null, null, null)) {
            for (String mode : List.of("missing", "cycle", "hidden", "exported", "exploded")) {
                manager.setLocationFromPaths(StandardLocation.MODULE_PATH, List.of(Path.of(args[0], mode)));
                try {
                    manager.getServiceLoader(StandardLocation.MODULE_PATH, ResourceBundleProvider.class);
                    throw new AssertionError(mode);
                } catch (FindException | ResolutionException | LayerInstantiationException e) {
                    System.out.println(mode + " " + e.getClass().getName());
                    // The starting node depends on module traversal order.
                    String message = e.getMessage();
                    if (mode.equals("cycle")) {
                        if (!message.equals("Cycle detected: example.provider -> example.support -> example.provider")
                            && !message.equals("Cycle detected: example.support -> example.provider -> example.support"))
                            throw new AssertionError(message);
                    } else {
                        System.out.println(message);
                    }
                }
            }
        }
    }
}
JAVA
javac --release "$version" -d "$work/app" "$work/ServiceErrors.java"
jar cfe "$work/app.jar" ServiceErrors -C "$work/app" .
src="$work/src"
# Compile each side against a dependency with no outgoing edges.
for name in provider support; do
    echo "module example.$name {}" >"$src/module-info.java"
    javac --release "$version" -d "$work/stub/$name" "$src/module-info.java"
done
cat >"$src/plugin/Sample.java" <<'JAVA'
package plugin;
public class Sample implements java.util.spi.ResourceBundleProvider {
    public java.util.ResourceBundle getBundle(String name, java.util.Locale locale) { return null; }
}
JAVA
echo 'module example.provider { requires example.support; provides java.util.spi.ResourceBundleProvider with plugin.Sample; }' >"$src/module-info.java"
javac --release "$version" --module-path "$work/stub/support" -d "$work/libs/exploded/provider" "$src/module-info.java" "$src/plugin/Sample.java"
jar cf "$work/libs/missing/provider.jar" -C "$work/libs/exploded/provider" .
echo 'package plugin; public class Other {}' >"$src/plugin/Other.java"
for mode in cycle hidden exported; do
    cp "$work/libs/missing/provider.jar" "$work/libs/$mode/"
    case "$mode" in
        cycle) directive='requires example.provider;' ;;
        hidden) directive='' ;;
        exported) directive='exports plugin;' ;;
    esac
    echo "module example.support { $directive }" >"$src/module-info.java"
    javac --release "$version" --module-path "$work/stub/provider" -d "$work/$mode" "$src/module-info.java" "$src/plugin/Other.java"
    jar cf "$work/libs/$mode/support.jar" -C "$work/$mode" .
done
cp -r "$work/hidden" "$work/libs/exploded/support"
"$java" -jar "$work/app.jar" "$work/libs" >"$work/ref"
target/debug/javawc-cli run --java-version "$version" --allow-dir "$work/libs::/libs" "$work/app.jar" -- /libs >"$work/out" || { cat "$work/ref" "$work/out"; exit 1; }
diff -u "$work/ref" "$work/out"
echo "PASS ServiceErrors (Java $version)"
