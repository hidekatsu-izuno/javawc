#!/usr/bin/env bash
# Only service binding can bring the implementation module into the graph.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for ns in javax jakarta; do
    src="$work/$ns/src"
    mkdir -p "$src"/{api,consumer,provider} "$work/$ns/lib"
    echo "module api { exports $ns.example.spi; }" >"$src/api/module-info.java"
    echo "package $ns.example.spi; public interface Message { String text(); }" >"$src/api/Message.java"
    echo "module provider { requires api; provides $ns.example.spi.Message with impl.Hello; }" >"$src/provider/module-info.java"
    cat >"$src/provider/Hello.java" <<JAVA
package impl;
public class Hello implements $ns.example.spi.Message {
    public String text() { return "hello"; }
}
JAVA
    echo "module consumer { requires api; uses $ns.example.spi.Message; }" >"$src/consumer/module-info.java"
    cat >"$src/consumer/Main.java" <<JAVA
package app;
import $ns.example.spi.Message;
public class Main {
    public static void main(String[] args) {
        System.out.println(Message.class.getName());
        for (Message m : java.util.ServiceLoader.load(Message.class))
            System.out.println(m.text());
    }
}
JAVA
    javac --release 11 --module-source-path "$src" -d "$work/$ns/out" "$src"/*/*.java
    for mod in api provider; do
        jar cf "$work/$ns/lib/$mod.jar" -C "$work/$ns/out/$mod" .
    done
    jar cfe "$work/$ns/app.jar" app.Main -C "$work/$ns/out/consumer" .
    java --module-path "$work/$ns/lib:$work/$ns/app.jar" -m consumer >"$work/$ns/expected"
done
for pair in 'javax jakarta' 'jakarta javax'; do
    read -r caller provider <<<"$pair"
    "$cli" run --module-path "$work/jakarta/lib/api.jar:$work/$provider/lib/provider.jar" \
        "$work/$caller/app.jar" >"$work/actual"
    diff -u "$work/jakarta/expected" "$work/actual"
    echo "PASS module services ($caller caller, $provider provider)"
done
"$cli" run --disable-javax-to-jakarta --module-path "$work/javax/lib" "$work/javax/app.jar" >"$work/actual"
diff -u "$work/javax/expected" "$work/actual"
echo 'PASS module services (translation disabled)'

mkdir -p "$work/META-INF/services"
echo impl.Hello >"$work/META-INF/services/javax.example.spi.Message"
jar cf "$work/automatic.jar" -C "$work/javax/out/provider" impl -C "$work" META-INF
"$cli" run --module-path "$work/jakarta/lib/api.jar:$work/automatic.jar" \
    "$work/jakarta/app.jar" >"$work/actual"
diff -u "$work/jakarta/expected" "$work/actual"
echo 'PASS automatic module with legacy service filename'

sed 's/package impl;/package jakarta.example.provider;/' \
    "$work/jakarta/src/provider/Hello.java" >"$work/Hello.java"
javac --release 11 -cp "$work/jakarta/lib/api.jar" -d "$work/modern" "$work/Hello.java"
echo javax.example.provider.Hello >"$work/META-INF/services/javax.example.spi.Message"
jar cf "$work/automatic.jar" -C "$work/modern" jakarta -C "$work" META-INF
"$cli" run --module-path "$work/jakarta/lib/api.jar:$work/automatic.jar" \
    "$work/javax/app.jar" >"$work/actual"
diff -u "$work/jakarta/expected" "$work/actual"
echo 'PASS automatic module with legacy provider name'

# With translation disabled, the old service name must not bind the provider.
mixed="$work/jakarta/lib/api.jar:$work/javax/lib/provider.jar"
java --module-path "$mixed:$work/jakarta/app.jar" -m consumer >"$work/expected"
"$cli" run --disable-javax-to-jakarta --module-path "$mixed" "$work/jakarta/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'PASS mixed module services remain distinct when disabled'
