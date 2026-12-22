#!/usr/bin/env bash
# Run the actual packaging plugins in a disposable project.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$(realpath "${JAVAWC_CLI:-target/debug/javawc-cli}")
java=${JAVAWC_REFERENCE_JAVA:-java}
release=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ {print $3}')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then set -- shade shadow; fi
for plugin in "$@"; do
    cp -R tests/fixtures/uber-jar "$work/$plugin"
    (
        cd "$work/$plugin"
        case "$plugin" in
            shade)
                mvn -q -DskipTests package
                mv app/target/shade.jar "$work/app.jar"
                ;;
            shadow)
                gradle --no-daemon --max-workers=1 -q :app:shadowJar
                mv app/build/libs/shadow.jar "$work/app.jar"
                ;;
            *) echo "usage: $0 [shade|shadow]..." >&2; exit 2 ;;
        esac
    )
    "$java" -jar "$work/app.jar" >"$work/expected"
    # A missing relocation or an unmerged descriptor must fail even if both VMs agree.
    printf '%s\n' bundled.library.External bundled.library.External app.Local 42 90 |
        LC_ALL=C sort >"$work/required"
    LC_ALL=C sort "$work/expected" | diff -u "$work/required" -
    "$cli" wasm --java-version "$release" "$work/app.jar" -o "$work/app.wasm"
    mv "$work/app.jar" "$work/$plugin.jar.hidden"
    "$cli" run "$work/app.wasm" >"$work/actual" || { cat "$work/actual"; exit 1; }
    diff -u "$work/expected" "$work/actual"
    echo "PASS $plugin (Java $release)"
done
