#!/usr/bin/env bash
# Only javac and the reference JVM use the Servlet API JARs.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

compare() {
    local ns=$1 api=$2 main=$3
    local dir="$work/$(basename "$api")"
    mkdir "$dir"
    local sources=(ServletExceptionProbe)
    if [[ $main == LegacyUnavailableProbe ]]; then sources+=("$main"); fi
    for source in "${sources[@]}"; do
        sed "s/^import jakarta[.]/import $ns./" "tests/fixtures/$source.java" >"$dir/$source.java"
    done
    javac --release 8 -Xlint:-options -cp "$api" -d "$dir/classes" "$dir"/*.java
    jar cfe "$dir/app.jar" "$main" -C "$dir/classes" .
    "$java" -cp "$dir/app.jar:$api" "$main" >"$dir/ref"
    "$cli" run --java-version "$version" "$dir/app.jar" >"$dir/out"
    diff -u "$dir/ref" "$dir/out"
    echo "PASS $main ($(basename "$api"), Java $version)"
}
if (( version >= 17 )); then
    compare jakarta "$repo/jakarta/servlet/jakarta.servlet-api/6.1.0/jakarta.servlet-api-6.1.0.jar" ServletExceptionProbe
fi
compare jakarta "$repo/jakarta/servlet/jakarta.servlet-api/5.0.0/jakarta.servlet-api-5.0.0.jar" LegacyUnavailableProbe
compare javax "$repo/javax/servlet/servlet-api/2.5/servlet-api-2.5.jar" LegacyUnavailableProbe
