#!/usr/bin/env bash
# Compare a WAR containing a distinguishable ContextKey and a sibling class.
# Arguments after the expected provider are forwarded to archive conversion.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
provider=${1:?expected provider (runtime or application)}
shift
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src=tests/fixtures/otel-provider
web=$work/war/WEB-INF
mkdir -p "$web/lib"
javac --release 8 -Xlint:-options -d "$work/lib" "$src"/io/opentelemetry/context/*.java
jar cf "$web/lib/provider.jar" -C "$work/lib" .
javac --release 8 -Xlint:-options -cp "$work/lib" -d "$web/classes" "$src/ProviderProbe.java"
jar cfe "$work/app.war" ProviderProbe -C "$work/war" .
case "$provider" in
    runtime) printf '%s\n' 0 direct true reflective 0 >"$work/expected" ;;
    application) java -cp "$web/classes:$work/lib" ProviderProbe >"$work/expected" ;;
    *) echo "unknown provider: $provider" >&2; exit 2 ;;
esac
"$cli" compile --java-version 25 "$@" "$work/app.war" -o "$work/app.wasm"
export JAVAWC_AOT_CACHE_DIR="$work/cache"
mkdir -m 700 "$JAVAWC_AOT_CACHE_DIR"
for attempt in 1 2; do
    "$cli" run "$work/app.wasm" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS ProviderProbe ($provider, attempt $attempt)"
done
