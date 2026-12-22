#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src="$work/src"
mkdir -p "$src"/{app,api,hidden,denied,plugin,javax/tools} "$work/libs"/{qualified,uses,provides,optional,application,platform} "$work/empty"
cat >"$src/app/Main.java" <<'JAVA'
package app;
import java.lang.module.ResolutionException;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
public class Main {
    public static void main(String[] args) throws Exception {
        var tool = ToolProvider.getSystemJavaCompiler();
        try (var manager = tool.getStandardFileManager(null, null, null)) {
            for (var mode : List.of("qualified", "uses", "provides", "optional", "application", "platform")) {
                System.out.println(mode);
                manager.setLocationFromPaths(StandardLocation.MODULE_PATH, List.of(Path.of(args[0], mode)));
                try {
                    var loader = manager.getServiceLoader(StandardLocation.MODULE_PATH, api.Service.class);
                    if (mode.equals("optional")) {
                        System.out.println("resolved");
                        continue;
                    }
                    if (!mode.equals("qualified")) throw new AssertionError(mode);
                    // Resolution sees the qualified export, but the target was
                    // absent when the application module was defined.
                    try {
                        loader.iterator().next();
                        throw new AssertionError(mode);
                    } catch (java.util.ServiceConfigurationError e) {
                        System.out.println(e.getMessage());
                        System.out.println(e.getCause().getClass().getName());
                    }
                } catch (ResolutionException error) {
                    if (mode.equals("qualified")) throw error;
                    System.out.println(error.getMessage());
                }
            }
            for (var path : List.of(StandardLocation.MODULE_PATH, StandardLocation.CLASS_PATH)) {
                manager.setLocationFromPaths(path, List.of(Path.of(args[0], "qualified")));
                try {
                    manager.getServiceLoader(path, denied.PrivateService.class);
                    throw new AssertionError(path);
                } catch (java.util.ServiceConfigurationError error) {
                    System.out.println(error.getMessage());
                }
            }
        }
    }
}
JAVA
echo 'package denied; public interface PrivateService {}' >"$src/denied/PrivateService.java"
echo 'package api; public interface Service {}' >"$src/api/Service.java"
echo 'package hidden; public interface Secret {}' >"$src/hidden/Secret.java"
cat >"$src/module-info.java" <<'JAVA'
module example.app {
    requires transitive java.compiler;
    exports api to example.plugin, jdk.compiler;
    opens hidden;
    uses api.Service;
    uses hidden.Secret;
}
JAVA
javac --release "$version" -Xlint:-module -d "$work/app" "$src/module-info.java" "$src/app/Main.java" "$src/denied/PrivateService.java" "$src/api/Service.java" "$src/hidden/Secret.java"
jar cfe "$work/app.jar" app.Main -C "$work/app" .
# Compile against a more permissive descriptor than the one present at runtime.
echo 'module example.app { exports api; exports hidden; }' >"$src/module-info.java"
javac --release "$version" -d "$work/stub" "$src/module-info.java" "$src/api/Service.java" "$src/hidden/Secret.java"
# The optional module is present at compile time only.
mkdir -p "$src/extra"
echo 'module example.extra { exports extra; }' >"$src/module-info.java"
echo 'package extra; public interface Feature {}' >"$src/extra/Feature.java"
javac --release "$version" -d "$work/extra-module" "$src/module-info.java" "$src/extra/Feature.java"
for mode in qualified uses provides optional; do
    directive=''
    service=api.Service
    case "$mode" in
        optional) directive='requires static example.extra; uses extra.Feature;' ;;
        uses) directive='uses hidden.Secret;' ;;
        provides) service=hidden.Secret ;;
    esac
    echo "package plugin; public class Sample implements $service {}" >"$src/plugin/Sample.java"
    echo "module example.plugin { requires example.app; $directive provides $service with plugin.Sample; }" >"$src/module-info.java"
    javac --release "$version" --module-path "$work/stub:$work/extra-module" -d "$work/$mode" "$src/module-info.java" "$src/plugin/Sample.java"
    jar cf "$work/libs/$mode/plugin.jar" -C "$work/$mode" .
done
# Add a package supplied by the application or by its transitive dependency.
echo 'package api; public class Other {}' >"$src/api/Other.java"
echo 'package javax.tools; public class Other {}' >"$src/javax/tools/Other.java"
javac --release 8 -Xlint:-options -d "$work/extra" "$src/api/Other.java" "$src/javax/tools/Other.java"
jar cf "$work/libs/application/plugin.jar" -C "$work/qualified" . -C "$work/extra" api
jar cf "$work/libs/platform/plugin.jar" -C "$work/qualified" . -C "$work/extra" javax
"$java" --module-path "$work/app.jar" -m example.app "$work/libs" >"$work/ref"
target/debug/javawc-cli run --java-version "$version" --module-path "$work/empty" --allow-dir "$work/libs::/libs" "$work/app.jar" -- /libs >"$work/out" || { cat "$work/ref" "$work/out"; exit 1; }
diff -u "$work/ref" "$work/out"
echo "PASS ServiceParents (Java $version)"
