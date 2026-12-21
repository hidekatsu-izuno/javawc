#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cli=target/debug/javawc-cli
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/LoggingConfigurationProbe.java
jar cfe "$work/probe.jar" LoggingConfigurationProbe -C "$work/classes" .
mkdir -p "$work/config/lib" "$work/config/conf"
printf '%s\n' 'custom=explicit\u0021' '.level=WARNING' >"$work/config/explicit"
: >"$work/config/empty"
if (($# == 0)); then set -- "${JAVAWC_REFERENCE_JAVA:-java}"; fi
for java in "$@"; do
    version=$("$java" -XshowSettings:properties -version 2>&1 |
        awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
    "$cli" compile --java-version "$version" "$work/probe.jar" -o "$work/probe.wasm"
    for mode in defaults explicit home; do
        reload=()
        ref=()
        guest=()
        case $mode in
            explicit)
                ref=("-Djava.util.logging.config.file=$work/config/explicit")
                guest=(-Djava.util.logging.config.file=/jdk/explicit) ;;
            home)
                subdir=conf
                if [[ $version == 8 ]]; then subdir=lib; fi
                printf 'custom=from-home\n' >"$work/config/$subdir/logging.properties"
                reload=("$work/config/$subdir/logging.properties")
                ref=("-Djava.util.logging.config.file=${reload[0]}") ;;
        esac
        "$java" "${ref[@]}" -jar "$work/probe.jar" "$work/config" "${reload[@]}" >"$work/reference"
        "$cli" run --allow-dir "$work/config::/jdk" -Djava.home=/jdk "${guest[@]}" "$work/probe.wasm" -- /jdk >"$work/guest"
        diff -u "$work/reference" "$work/guest"
        if [[ $(uname) == Linux ]]; then
            profile="$work/profile-$version"
            if [[ $mode == home ]]; then
                mkdir -p "$profile/javawc/$subdir"
                cp "${reload[0]}" "$profile/javawc/$subdir/"
            fi
            XDG_CONFIG_HOME="$profile" "$cli" run --allow-dir "$work/config::/jdk" "${guest[@]}" \
                "$work/probe.wasm" -- /jdk >"$work/guest"
            diff -u "$work/reference" "$work/guest"
        fi
        if [[ $mode == home ]]; then rm "$work/config/$subdir/logging.properties"; fi
        echo "PASS LoggingConfigurationProbe Java $version ($mode)"
    done
done
