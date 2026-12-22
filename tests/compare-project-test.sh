#!/usr/bin/env bash
# A plain main method, with no test framework on the class path.
set -euo pipefail
cd "$(dirname "$0")/.."
cli="$PWD/target/debug/javawc-cli"
jwc="$PWD/target/debug/jwc-cli"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/app" "$work/dev" "$work/repo/example/check/1"
cd "$work"
cat >Main.java <<'JAVA'
public class Main {
    public static void main(String[] args) throws Exception {
        System.out.println(System.getProperty("stage") + ":" + args[0]);
        try (java.io.InputStream in = Main.class.getResourceAsStream("/dev-marker")) {
            System.out.println(in == null ? "production" : "developer-" + in.read());
        }
    }
}
JAVA
javac --release 17 -d app Main.java
jar cfe demo.jar Main -C app .
cat >jwc.config.json <<'JSON'
{
  "project":{"name":"demo","mainClass":"Main"},
  "compile":["--release","17"],
  "run":["-Dstage=run","--allow-dir",""],
  "test":["-Dstage=test","--allow-dir",""],
  "build":{"repositories":["repo"]},
  "devDependencies":{"example:check":"1"}
}
JSON
"$cli" wasm --config jwc.config.json demo.jar -o demo.wasm
cp demo.wasm original
"$cli" run --config jwc.config.json demo.wasm -- before >actual
printf 'run:before\nproduction\n' >expected
diff -u expected actual
test ! -f jwc.test.lock
"$jwc" test --help >/dev/null
test ! -f jwc.test.lock
base=repo/example/check/1/check-1
printf 'D' >dev/dev-marker
jar cf "$base.jar" -C dev .
echo '<project><groupId>example</groupId><artifactId>check</artifactId><version>1</version></project>' >"$base.pom"
"$jwc" test --java-version 17 demo.jar -- jar >actual
printf 'test:jar\ndeveloper-68\n' >expected
diff -u expected actual
test -s jwc.test.lock
test ! -e jwc.lock
"$jwc" --config jwc.config.json test -Dstage=override demo.wasm -- wasm >actual
printf 'override:wasm\ndeveloper-68\n' >expected
diff -u expected actual
cmp original demo.wasm
"$cli" run --config jwc.config.json demo.wasm -- after >actual
printf 'run:after\nproduction\n' >expected
diff -u expected actual
cp demo.wasm missing.wasm
if "$cli" test missing.wasm >out 2>error; then exit 1; fi
grep 'missing.jar' error
echo 'PASS test arguments, devDependencies and isolated Wasm regeneration'
