#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp docs/jwc.config.json "$work/"
cd "$work"

for action in run serve; do
    printf '{"%s":["--allow-env","","--allow-dir","","--allow-net",""]}\n' "$action" > grants.json
    "$cli" "$action" --config grants.json --help > grants-help.txt
    for resource in env dir net; do
        grep -Fq -- "--allow-$resource" grants-help.txt
        if "$cli" "$action" "--$resource" "" --help >stdout 2>stderr; then
            echo "accepted obsolete option --$resource" >&2
            exit 1
        fi
        grep -Fq -- "--$resource" stderr
    done
done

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
# A plain Wasm export must run through the embedded engine even if a
# different Wasmtime executable is installed.
mkdir tools
printf '#!/bin/sh\nexit 97\n' > tools/wasmtime
chmod +x tools/wasmtime
printf '\0asm\001\0\0\0\001\005\001\140\0\001\177\003\002\001\0\007\012\001\006answer\0\0\012\006\001\004\0\101\052\013' > plain.wasm
PATH="$PWD/tools:$PATH" "$cli" run --invoke answer plain.wasm > actual
grep -qx 42 actual
# With no Java imports, both component paths must still reach the embedded
# runtime. An invalid port lets us verify the config override without binding.
printf '\0asm\015\0\1\0' > empty.wasm
if PATH="$PWD/tools:$PATH" "$cli" run --invoke missing empty.wasm >stdout 2>stderr; then
    exit 1
fi
grep -Fq 'no component function named missing' stderr
if PATH="$PWD/tools:$PATH" "$cli" serve --listen=127.0.0.1:invalid --config jwc.config.json empty.wasm >stdout 2>stderr; then
    exit 1
fi
grep -Fq 'binding HTTP listener' stderr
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
for args in "" "probe.jar" "--config jwc.config.json probe.jar" "inspect probe.jar"; do
    read -ra argv <<<"$args"
    if "$cli" "${argv[@]}" >stdout 2>stderr; then
        echo "accepted missing or invalid subcommand: $args" >&2
        exit 1
    fi
    grep -q 'expected a subcommand' stderr
done
test ! -e probe.wasm
for action in compile native run; do
    "$cli" "$action" --disable-javax-to-jakarta --help >help.txt
    grep -q -- '--disable-javax-to-jakarta' help.txt
    for option in --javax-to-jakarta --no-javax-to-jakarta; do
        if "$cli" "$action" "$option" --help >stdout 2>stderr; then
            echo "accepted obsolete option $option" >&2
            exit 1
        fi
        grep -Fq -- "$option" stderr
    done
done
"$cli" compile --config=jwc.config.json probe.jar -o probe.wasm
"$cli" run --config jwc.config.json probe.wasm -- --config missing.json > actual
printf '%s\n' true local 'Example App' --config missing.json > expected
diff -u expected actual

cat > jwc.config.json <<'JSON'
{
  "compile": ["--output", "default.wasm"],
  "run": ["--allow-env", "APP_MODE=file", "-Dapp.name=file", "-Djava.security.manager=default", "-Djava.security.policy=missing.policy"],
  "serve": ["--listen=127.0.0.1:8080", "--max-locales", "2", "--ipp-uri", "ipp://printer.local/print"]
}
JSON
"$cli" serve --config jwc.config.json --max-locales -1 --help > serve-help.txt
grep -q -- '--max-locales' serve-help.txt
"$cli" serve --config jwc.config.json --ipp-uri ipps://printer.example/print --help > serve-help.txt
grep -q -- '--ipp-uri' serve-help.txt
for count in -2 2147483648 invalid; do
    if "$cli" serve --max-locales "$count" --help >stdout 2>stderr; then
        echo "accepted invalid locale limit $count" >&2
        exit 1
    fi
    grep -q -- '--max-locales requires' stderr
done
"$cli" --config jwc.config.json compile probe.jar -o override.wasm
test -s override.wasm
test ! -e default.wasm
printf '%s\n' true cli 'CLI name' > expected
for release in 8 11 17 21 25; do
    "$cli" --config jwc.config.json run --java-version "$release" --allow-dir "" --allow-net "" --allow-env APP_MODE=cli '-Dapp.name=CLI name' probe.jar > actual
    diff -u expected actual
done

reject() {
    if "$cli" "$@" >stdout 2>stderr; then
        echo "unexpected success: $*" >&2
        exit 1
    fi
    grep -q 'jwc.config.json' stderr
}
for invalid in '[]' '{"inspect":[]}' '{"sandbox":{}}' '{"run":["--config","other"]}' '{"run":["--"]}' '{"run":["probe.jar"]}' '{"run":["--allow-env"]}' '{"run":[],"run":[]}' '{"run":[1]}' '{"compile":["--listen","localhost"]}'; do
    echo "$invalid" > jwc.config.json
    reject run --config jwc.config.json --help
done
"$cli" run --help | grep -q -- '--config'
reject serve --config jwc.config.json --help
echo "CLI configuration checks passed"
