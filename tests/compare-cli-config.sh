#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp docs/jwc.config.json "$work/"
cd "$work"

cat > Probe.java <<'JAVA'
public class Probe {
    public static void main(String[] args) {
        System.out.println(System.getSecurityManager() == null);
        System.out.println(System.getenv("APP_MODE"));
        System.out.println(System.getProperty("app.name"));
        for (String arg : args) System.out.println(arg);
    }
}
JAVA
javac --release 8 -d . Probe.java
jar cfe probe.jar Probe Probe.class
"$cli" serve --config jwc.config.json --listen 127.0.0.1:9090 --help > serve-help.txt
grep -q -- '--listen' serve-help.txt
# An empty component uses the external Wasmtime CLI. Check its argv without
# starting a server, including the override of the sample config's address.
printf '\0asm\015\0\1\0' > empty.wasm
JAVAWC_WASMTIME=echo "$cli" serve --listen=127.0.0.1:9090 --config jwc.config.json empty.wasm > argv
grep -Fq 'serve --addr 127.0.0.1:9090 ' argv
for option in --listen= --listen --addr; do
    if "$cli" serve "$option" --help >stdout 2>stderr; then
        echo "accepted invalid serve option $option" >&2
        exit 1
    fi
    grep -Fq -- "${option%=}" stderr
done
if "$cli" serve --listen=localhost:8080 --listen localhost:9090 --help >stdout 2>stderr; then
    echo 'accepted duplicate --listen' >&2
    exit 1
fi
grep -q -- '--listen' stderr
"$cli" --config jwc.config.json inspect probe.jar > inspect.txt
"$cli" compile --config=jwc.config.json probe.jar -o probe.wasm
"$cli" run --config jwc.config.json probe.wasm -- --config missing.json > actual
printf '%s\n' true local 'Example App' --config missing.json > expected
diff -u expected actual

cat > jwc.config.json <<'JSON'
{
  "compile": ["--output", "default.wasm"],
  "run": ["--env", "APP_MODE=file", "-Dapp.name=file", "-Djava.security.manager=default", "-Djava.security.policy=missing.policy"],
  "serve": ["--listen=127.0.0.1:8080", "--max-locales", "2"]
}
JSON
"$cli" serve --config jwc.config.json --max-locales -1 --help > serve-help.txt
grep -q -- '--max-locales' serve-help.txt
for count in -2 2147483648 invalid; do
    if "$cli" serve --max-locales "$count" --help >stdout 2>stderr; then
        echo "accepted invalid locale limit $count" >&2
        exit 1
    fi
    grep -q -- '--max-locales requires' stderr
done
"$cli" --config jwc.config.json probe.jar -o override.wasm
test -s override.wasm
test ! -e default.wasm
printf '%s\n' true cli 'CLI name' > expected
for release in 8 11 17 21 25; do
    "$cli" --config jwc.config.json run --java-version "$release" --env APP_MODE=cli '-Dapp.name=CLI name' probe.jar > actual
    diff -u expected actual
done

reject() {
    if "$cli" "$@" >stdout 2>stderr; then
        echo "unexpected success: $*" >&2
        exit 1
    fi
    grep -q 'jwc.config.json' stderr
}
for invalid in '[]' '{"sandbox":{}}' '{"run":["--config","other"]}' '{"run":["--"]}' '{"run":["probe.jar"]}' '{"run":["--env"]}' '{"run":[],"run":[]}' '{"run":[1]}' '{"compile":["--listen","localhost"]}'; do
    echo "$invalid" > jwc.config.json
    reject run --config jwc.config.json --help
done
"$cli" run --help | grep -q -- '--config'
reject serve --config jwc.config.json --help
echo "CLI configuration checks passed"
