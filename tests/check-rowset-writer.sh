#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
h2=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}/com/h2database/h2/2.5.252/h2-2.5.252.jar
options=()
case ${1:-} in
    --proxy|--literal-proxy) options=("$1"); shift ;;
esac
build_writer_jar() {
    local name=$1
    shift
    mkdir "$work/$name"
    java tests/fixtures/GenerateRowSetAdapters.java "$@" >"$work/Adapters.java"
    javac -encoding UTF-8 --release 8 -Xlint:-options -d "$work/$name" "$work/Adapters.java" tests/fixtures/RowSetWriterProbe.java
    jar cfe "$work/$name.jar" RowSetWriterProbe -C "$work/$name" .
}
if [[ ${1:-} == --profile ]]; then
    build_writer_jar proxy --proxy
    build_writer_jar literal-proxy --literal-proxy
    JAVAWC_MEASURE_DIR="$work" cargo test --offline --locked --lib \
        size_profile::rowset_proxy_code_sizes -- --ignored --nocapture
    exit
fi
build_writer_jar test "${options[@]}"
if [[ -f $h2 ]]; then javac -encoding UTF-8 -d "$work" tests/fixtures/RowSetH2Replay.java; fi
if (($# == 0)); then set -- 8 11 17 21 25; fi
for version in "$@"; do
    target/debug/javawc-cli wasm --java-version "$version" "$work/test.jar" -o "$work/test.wasm"
    echo "Java $version ${options[0]:-adapters} Wasm $(wc -c < "$work/test.wasm") bytes"
    target/debug/javawc-cli run "$work/test.wasm" >"$work/sql"
    grep -Fxq 'PASS RowSetWriterProbe' "$work/sql"
    if [[ -f $h2 ]]; then
        java -cp "$work:$h2" RowSetH2Replay "$work/sql"
        echo "PASS H2 SQL replay Java $version"
    fi
    echo "PASS RowSetWriterProbe Java $version"
done
