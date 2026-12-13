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
        for (String path : args) {
            System.out.println(read(loader.getResourceAsStream(path)));
            var url = loader.getResource(path);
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
javac --release 17 -d "$root" "$work/Probe.java"
mkdir -p "$root/META-INF/services" "$work/api"
echo 'package jakarta.example.extension; public interface Service {}' >"$work/api/Service.java"
javac --release 17 -d "$root" "$work/api/Service.java"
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
printf E >"$root/jakarta/xml/parsers/protected.bin"
jar cfe "$work/app.jar" javax.ws.rs.example.Probe -C "$root" .
paths=(javax/example/extension/data.bin META-INF/services/javax.example.extension.Service
       META-INF/services/jakarta.json.spi.JsonProvider META-INF/services/javax.ws.rs.ext.Providers
       META-INF/services/jakarta.ws.rs.ext.Providers META-INF/services/javax.xml.parsers.SAXParserFactory
       javax/example/extension/shared.bin
       jakarta/example/extension/shared.bin javax/xml/parsers/protected.bin)
java -jar "$work/app.jar" "${paths[@]}" >"$work/expected"
"$cli" run --no-javax-to-jakarta "$work/app.jar" -- "${paths[@]}" >"$work/off"
diff -u "$work/expected" "$work/off"
java -jar "$work/app.jar" jakarta/example/extension/data.bin META-INF/services/jakarta.example.extension.Service \
    META-INF/services/javax.json.spi.JsonProvider "${paths[@]:3}" >"$work/expected"
"$cli" run "$work/app.jar" -- "${paths[@]}" >"$work/on"
diff -u "$work/expected" "$work/on"
echo 'PASS Jakarta package resources (relative, inferred, collision, Java SE and disabled)'
