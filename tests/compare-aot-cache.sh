#!/usr/bin/env bash
# Exercise the Linux CLI cache across processes using a single Java archive.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'chmod u+w "$work/xdg/javawc/aot" 2>/dev/null || true; rm -rf "$work"' EXIT
export TMPDIR="$work/tmp" XDG_CACHE_HOME="$work/xdg"
mkdir -p "$TMPDIR" "$XDG_CACHE_HOME/javawc/aot"
chmod 500 "$XDG_CACHE_HOME/javawc/aot"
fallback="$TMPDIR/javawc-aot-$(id -u)"

javac --release 11 -d "$work/classes" tests/fixtures/FindSpecialProbe.java
jar cfe "$work/app.jar" FindSpecialProbe -C "$work/classes" .
java -jar "$work/app.jar" >"$work/reference"
"$cli" compile "$work/app.jar" -o "$work/app.wasm"

compare() {
    "$cli" run --allow-dir "" "$@" -- >"$work/actual"
    diff -u "$work/reference" "$work/actual"
}

compare --no-aot-cache "$work/app.wasm"
test ! -e "$fallback"
compare "$work/app.jar"
files=("$fallback"/*.cwasm)
test "${#files[@]}" -eq 1
entry=$(stat -c '%i %s %y' "${files[0]}")
compare "$work/app.wasm"
compare "$work/app.jar"
after=("$fallback"/*.cwasm)
test "${#after[@]}" -eq 1
test "$entry" = "$(stat -c '%i %s %y' "${files[0]}")"
test -z "$(ls -A "$XDG_CACHE_HOME/javawc/aot")"

printf '{"run":["--aot-cache-dir","%s"]}\n' "$work/off" >"$work/jwc.config.json"
compare --config "$work/jwc.config.json" "$work/app.wasm"
test -f "$work/off/${files[0]##*/}"
echo 'PASS Linux AOT cache'
