#!/usr/bin/env bash
# Pass individual fixture names to restrict this to a particular JNDI surface.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then
    set -- JndiLdapProbe JndiNameProbe JndiResolutionProbe JndiContextProbe JndiReferenceProbe JndiProviderProbe JndiFactoryProbe \
        JndiDirectoryProbe InitialDirContextProbe JndiEventProbe
fi
for probe in "$@"; do
    javac --release 8 -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
    java -jar "$work/$probe.jar" > "$work/expected"
    "$cli" compile --java-version "${JAVAWC_JAVA_VERSION:-25}" "$work/$probe.jar" -o "$work/$probe.wasm"
    "$cli" run "$work/$probe.wasm" > "$work/actual"
    diff -u "$work/expected" "$work/actual"
    echo "PASS $probe"
done
