#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 | awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src="$work/src"
mkdir -p "$src"/{example.app/api,example.plugin/plugin,example.details/details,example.unused/unused,example.missing} "$work/libs" "$work/empty"
cat >"$src/example.app/module-info.java" <<'JAVA'
module example.app {
    requires java.compiler;
    exports api;
    uses api.Greeting;
}
JAVA
echo 'package api; public interface Greeting { String text(); }' >"$src/example.app/api/Greeting.java"
echo 'package api; public interface Details { int number(); }' >"$src/example.app/api/Details.java"
echo 'package api; public interface Unused {}' >"$src/example.app/api/Unused.java"
cat >"$src/example.app/api/Main.java" <<'JAVA'
package api;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
public class Main {
    public static void main(String[] args) throws Exception {
        try (var manager = ToolProvider.getSystemJavaCompiler().getStandardFileManager(null, null, null)) {
            for (var location : List.of(StandardLocation.MODULE_PATH, StandardLocation.ANNOTATION_PROCESSOR_MODULE_PATH)) {
                manager.setLocationFromPaths(location, List.of(Path.of(args[0])));
                var loader = manager.getServiceLoader(location, Greeting.class);
                var provider = loader.stream().findFirst().orElseThrow();
                System.out.println(provider.type().getName());
                System.out.println(provider.get().text());
                loader.reload();
                System.out.println(loader.iterator().next().text());
                var details = manager.getServiceLoader(location, Details.class);
                System.out.println(details.iterator().next().number());
            }
        }
    }
}
JAVA
# The application does not use Details directly. Only the selected plugin binds it.
echo 'module example.details { requires example.app; provides api.Details with details.Info; }' >"$src/example.details/module-info.java"
echo 'package details; public class Info implements api.Details { public int number() { return 42; } }' >"$src/example.details/details/Info.java"
echo 'module example.plugin { requires example.app; requires static example.missing; uses api.Details; provides api.Greeting with plugin.Sample; }' >"$src/example.plugin/module-info.java"
echo 'package plugin; public class Sample implements api.Greeting { public String text() { return "hello"; } }' >"$src/example.plugin/plugin/Sample.java"
# A provider for a service absent from the parent uses directives must stay unresolved.
echo 'module example.unused { requires example.app; requires example.missing; provides api.Unused with unused.Other; }' >"$src/example.unused/module-info.java"
echo 'package unused; public class Other implements api.Unused {}' >"$src/example.unused/unused/Other.java"
echo 'module example.missing {}' >"$src/example.missing/module-info.java"
javac --release "$version" --module-source-path "$src" -d "$work/classes" -m example.app,example.plugin,example.unused,example.details
jar cfe "$work/app.jar" api.Main -C "$work/classes/example.app" .
for name in details plugin unused; do
    jar cf "$work/libs/$name.jar" -C "$work/classes/example.$name" .
done
"$java" --module-path "$work/app.jar" -m example.app "$work/libs" >"$work/ref"
target/debug/javawc-cli run --java-version "$version" --module-path "$work/empty" --allow-dir "$work/libs::/libs" "$work/app.jar" -- /libs >"$work/out" || { cat "$work/out"; exit 1; }
diff -u "$work/ref" "$work/out"
echo "PASS ToolsApplicationServices (Java $version)"
