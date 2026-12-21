#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/ref" "$work/out"
compare_probe() {
    local probe=$1 release=$2
    shift 2
    javac --release "$release" -encoding UTF-8 -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java" "$@"
    jar cfe "$work/app.jar" "$probe" -C "$work/$probe" .
    (cd "$work/ref" && "$java" -Dfile.encoding=UTF-8 -jar ../app.jar) >"$work/reference"
    "$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" >"$work/actual"
    diff -u "$work/reference" "$work/actual"
    diff -rq "$work/ref" "$work/out"
    echo "PASS $probe (Java $version)"
}
if [[ ${1:-} == --stream-overrides ]]; then
    compare_probe StreamOverridesProbe 8
    if (( version >= 11 )); then compare_probe FileTransferProbe 11; fi
    exit 0
fi
compare_probe WriteLinesProbe 8
if (( version >= 11 )); then
    compare_probe WriteStringProbe 11 tests/fixtures/CustomCoderProbe.java
fi
