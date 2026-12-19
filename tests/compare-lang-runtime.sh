#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if (( $# == 0 )); then
    set -- SwitchBootstrapProbe BufferPoolProbe ReflectDeclarationsProbe StringConcatFactoryProbe ModuleCompositionProbe ModuleTextProbe ModuleBindProbe ModuleExportsProbe ModuleLayerProbe \
        ModuleControllerProbe LockConditionsProbe LoggingManagerProbe LoggingHandlersProbe LoggingDestinationProbe \
        ZoneCustomRulesProbe ZoneHistoryProbe ZoneProviderProbe ZoneSavingsProbe \
        NullCipherProbe CipherStreamsProbe CryptoProviderProbe JceServicesProbe XmlDsigSpecProbe XmlKeyInfoProbe
fi
failed=0
for probe in "$@"; do
    classes="$work/$probe"
    javac --release 25 -d "$classes" "tests/fixtures/$probe.java"
    jar cfe "$classes.jar" "$probe" -C "$classes" .
    runner=()
    reference=()
    flags=()
    args=()
    if [[ $probe == LoggingDestinationProbe ]]; then
        mkdir -p "$work/reference" "$work/guest"
        reference=("$work/reference")
        flags=(--dir "$work/guest::/logs")
        args=(-- /logs)
        if [[ ${JAVAWC_TEST_LOG_SOCKET:-0} == 1 ]]; then
            runner=(python3 tests/fixtures/log_socket.py)
        fi
    fi
    "${runner[@]}" java -jar "$classes.jar" "${reference[@]}" >"$work/expected"
    if "${runner[@]}" target/debug/javawc-cli run --java-version 25 "${flags[@]}" "$classes.jar" "${args[@]}" >"$work/actual" &&
       diff -u "$work/expected" "$work/actual"; then
        echo "PASS $probe"
    else
        echo "FAIL $probe" >&2
        failed=1
    fi
done
exit "$failed"
