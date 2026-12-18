#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
probe=DefinedValidationProbe
bodies=(Body)
release=17
if [[ ${1:-} == --initialization ]]; then
    shift
    probe=DefinedInitializationProbe
    bodies=(Action Create ByName)
elif [[ ${1:-} == --construction ]]; then
    shift
    probe=DefinedConstructionProbe
    bodies=(AbstractType Choice)
    release=8
elif [[ ${1:-} == --archive-members ]]; then
    shift
    probe=DefinedArchiveMemberProbe
    bodies=(Reader)
    release=8
elif [[ ${1:-} == --static-reference ]]; then
    shift
    probe=DefinedStaticReferenceProbe
    bodies=(Reader)
    release=8
elif [[ ${1:-} == --field-order ]]; then
    shift
    probe=DefinedFieldOrderProbe
    bodies=(Instance Failure)
    release=8
elif [[ ${1:-} == --order ]]; then
    shift
    probe=DefinedAccessorOrderProbe
    bodies=(Action Create Receiver)
    release=8
fi
javac --release "$release" -d "$work/c" "tests/fixtures/$probe.java"
for body in "${bodies[@]}"; do
    name=$body
    if [[ $body == Body ]]; then name=body; fi
    if [[ $probe == DefinedConstructionProbe ]]; then
        cp "$work/c/$probe\$$body.class" "$work/c/$name.bin"
    else
        mv "$work/c/$probe\$$body.class" "$work/c/$name.bin"
    fi
done
jar cfe "$work/app.jar" "$probe" -C "$work/c" .
if (( $# == 0 )); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ {sub(/^1\./, "", $3); print $3}')
    "$java" -jar "$work/app.jar" > "$work/reference"
    "$cli" run --java-version "$version" "$work/app.jar" > "$work/actual"
    diff -u "$work/reference" "$work/actual"
    echo "PASS $probe (Java $version)"
done
