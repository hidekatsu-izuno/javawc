#!/usr/bin/env bash
# Compare a WAR containing a distinguishable ContextKey and a sibling class.
# Arguments after the expected provider are forwarded to archive conversion.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
provider=${1:-matrix}
if (( $# )); then shift; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src=tests/fixtures/otel-provider
web=$work/war/WEB-INF
mkdir -p "$web/lib"
javac --release 8 -Xlint:-options -d "$work/lib" "$src"/io/opentelemetry/context/*.java
jar cf "$web/lib/provider.jar" -C "$work/lib" .
javac --release 8 -Xlint:-options -cp "$work/lib" -d "$web/classes" "$src/ProviderProbe.java"
jar cfe "$work/app.war" ProviderProbe -C "$work/war" .
printf '%s\n' true 0 direct true reflective 0 >"$work/runtime"
java -cp "$web/classes:$work/lib" ProviderProbe >"$work/application"
mkdir -m 700 "$work/cache"

compare() {
    local expected=$1
    shift
    "$cli" run --allow-dir "" --aot-cache-dir "$work/cache" "$@" >"$work/actual"
    diff -u "$work/$expected" "$work/actual"
    echo "PASS $expected ($*)"
}

case "$provider" in
    runtime|application)
        "$cli" wasm --command --java-version 25 "$@" "$work/app.war" -o "$work/app.wasm"
        for attempt in 1 2; do
            compare "$provider" "$work/app.wasm"
            echo "PASS ProviderProbe ($provider, attempt $attempt)"
        done
        exit 0 ;;
    matrix) ;;
    *) echo "unknown provider: $provider" >&2; exit 2 ;;
esac

cat >"$work/jwc.config.json" <<'JSON'
{"wasm":["--enable-opentelemetry"],"run":["--enable-opentelemetry"]}
JSON
config=(--config "$work/jwc.config.json")
"$cli" wasm --command --java-version 25 "$work/app.war" -o "$work/application.wasm"
"$cli" wasm --command --java-version 25 "${config[@]}" "$work/app.war" -o "$work/runtime.wasm"
for mode in application runtime; do
    compare "$mode" "$work/$mode.wasm"
done
if [[ $(uname) == Linux ]]; then
    files=("$work/cache"/*.cwasm)
    test "${#files[@]}" -eq 2
    metadata=$(stat -c '%i %s %y' "${files[@]}")
fi
for mode in runtime application; do
    compare "$mode" "$work/$mode.wasm"
done
if [[ $(uname) == Linux ]]; then
    test "$metadata" = "$(stat -c '%i %s %y' "$work/cache"/*.cwasm)"
fi
compare runtime --command --java-version 25 "${config[@]}" "$work/app.war"
compare application --command --java-version 25 "${config[@]}" --disable-opentelemetry "$work/app.war"
compare runtime --command --java-version 25 --enable-opentelemetry "$work/app.war"
"$cli" wasm --command --java-version 25 "${config[@]}" --disable-opentelemetry "$work/app.war" -o "$work/override.wasm"
compare application "$work/override.wasm"
for mode in runtime application; do
    flags=()
    if [[ $mode == runtime ]]; then flags+=(--enable-opentelemetry); fi
    "$cli" wasm --command --java-version 25 "${flags[@]}" --split-jar provider.jar \
        "$work/app.war" -o "$work/split-$mode.wasm"
    test -s "$work/split-$mode.libs/provider.wasm"
    compare "$mode" "$work/split-$mode.wasm"
done
jar cfe "$work/app.jar" ProviderProbe -C "$web/classes" . -C "$work/lib" .
compare application --java-version 25 "$work/app.jar"
compare runtime --java-version 25 --enable-opentelemetry "$work/app.jar"
reject_selection() {
    if "$cli" run --allow-dir "" --aot-cache-dir "$work/cache" "$@" 2>"$work/err"; then
        echo "unexpected provider change after conversion ($*)" >&2
        exit 1
    fi
    grep -q 'requires a JAR or WAR' "$work/err"
}
reject_selection "${config[@]}" "$work/application.wasm"
# Even repeating the original choice is invalid for a preconverted module.
for flag in --enable-opentelemetry --disable-opentelemetry; do
    printf '{"run":["%s"]}\n' "$flag" >"$work/run-only.json"
    for mode in application runtime; do
        reject_selection "$flag" "$work/$mode.wasm"
        reject_selection --config "$work/run-only.json" "$work/$mode.wasm"
    done
done

# Reuse both the output path and cache across changes to the provider.
for archive in jar war; do
    for mode in application runtime application; do
        flags=()
        if [[ $mode == runtime ]]; then flags+=(--enable-opentelemetry); fi
        "$cli" wasm --command --java-version 25 "${flags[@]}" "$work/app.$archive" -o "$work/rebuilt.wasm"
        compare "$mode" "$work/rebuilt.wasm"
    done
done
echo "PASS ProviderProbe (application and runtime, config overrides, local JMX, split JAR and AOT cache)"
