#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/Probe.java" <<'JAVA'
package javax.ws.rs.example;
import java.io.InputStream;

public class Probe {
    static int read(InputStream stream) throws Exception {
        if (stream == null) return -1;
        try (stream) { return stream.read(); }
    }
    public static void main(String[] args) throws Exception {
        ClassLoader loader = Probe.class.getClassLoader();
        System.out.println(read(Probe.class.getResourceAsStream("relative.bin")));
        System.out.println(read(jakarta.example.extension.Service.class.getResourceAsStream(args[0])));
        for (int i = 1; i < args.length; i++) {
            String path = args[i];
            System.out.println(read(loader.getResourceAsStream(path)));
            var url = loader.getResource(path);
            System.out.println(url != null);
            System.out.println(url == null ? -1 : read(url.openStream()));
            var urls = loader.getResources(path);
            while (urls.hasMoreElements()) {
                System.out.println(read(urls.nextElement().openStream()));
            }
        }
    }
}
JAVA
root="$work/classes"
mkdir -p "$root/META-INF/services" "$work/api"
echo 'package jakarta.example.extension; public interface Service {}' >"$work/api/Service.java"
javac --release 17 -d "$root" "$work/api/Service.java" "$work/Probe.java"
services="$root/META-INF/services"
printf 'ExampleProvider\n' >"$services/jakarta.example.extension.Service"
printf 'ModernProvider\n' >"$services/jakarta.ws.rs.ext.Providers"
printf 'LegacyProvider\n' >"$services/javax.ws.rs.ext.Providers"
printf 'ParserProvider\n' >"$services/jakarta.xml.parsers.SAXParserFactory"
printf 'JsonProvider\n' >"$services/javax.json.spi.JsonProvider"
mkdir -p "$root"/{javax,jakarta}/example/extension "$root/jakarta/xml/parsers"
printf A >"$root/javax/ws/rs/example/relative.bin"
printf B >"$root/jakarta/example/extension/data.bin"
printf C >"$root/jakarta/example/extension/shared.bin"
printf D >"$root/javax/example/extension/shared.bin"
printf G >"$root/javax/example/extension/legacy.bin"
mkdir -p "$root/javax/annotation" "$root/javax/example/unrelated"
printf H >"$root/javax/annotation/legacy.bin"
printf I >"$root/javax/example/unrelated/legacy.bin"
printf E >"$root/jakarta/xml/parsers/protected.bin"
mkdir -p "$root/jakarta/example/extension/sub"
printf F >"$root/jakarta/example/extension/sub/nested.bin"
jar cfe "$work/app.jar" javax.ws.rs.example.Probe -C "$root" .
directories=(javax/example/extension/sub/ javax/example/extension/sub
             jakarta/ws/rs/example/ jakarta/ws/rs/example)
paths=(jakarta/example/extension/legacy.bin jakarta/annotation/legacy.bin
       jakarta/example/unrelated/legacy.bin javax/example/extension/data.bin META-INF/services/javax.example.extension.Service
       META-INF/services/jakarta.json.spi.JsonProvider META-INF/services/javax.ws.rs.ext.Providers
       META-INF/services/jakarta.ws.rs.ext.Providers META-INF/services/javax.xml.parsers.SAXParserFactory
       javax/example/extension/shared.bin
       jakarta/example/extension/shared.bin javax/xml/parsers/protected.bin
       javax/xml/parsers/ javax/xml/parsers)
java -jar "$work/app.jar" legacy.bin "${paths[@]}" "${directories[@]}" >"$work/expected"
"$cli" run --disable-javax-to-jakarta "$work/app.jar" -- legacy.bin "${paths[@]}" "${directories[@]}" >"$work/off"
diff -u "$work/expected" "$work/off"
java -jar "$work/app.jar" /javax/example/extension/legacy.bin \
    javax/example/extension/legacy.bin javax/annotation/legacy.bin \
    jakarta/example/unrelated/legacy.bin jakarta/example/extension/data.bin META-INF/services/jakarta.example.extension.Service \
    META-INF/services/javax.json.spi.JsonProvider "${paths[@]:6}" \
    jakarta/example/extension/sub/ jakarta/example/extension/sub \
    javax/ws/rs/example/ javax/ws/rs/example >"$work/expected"
"$cli" run "$work/app.jar" -- legacy.bin "${paths[@]}" "${directories[@]}" >"$work/on"
diff -u "$work/expected" "$work/on"
echo 'PASS Jakarta package resources (directories, relative, inferred, collision, Java SE and disabled)'
