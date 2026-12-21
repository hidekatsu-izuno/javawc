#!/usr/bin/env bash
# Guest paths are javawc-specific. No access to the host JDK is required.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/JavaHomeProbe.java
jar cfe "$work/app.jar" JavaHomeProbe -C "$work/classes" .
echo '{"run":["-Djava.home=/from-config"]}' > "$work/jwc.config.json"
guest=/home/javawc/.config/javawc
for version in 8 11 17 21 25; do
    wasm="$work/app.wasm"
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$wasm"
    env -u HOME -u XDG_CONFIG_HOME "$cli" run "$wasm" -- "$guest"
    "$cli" --config "$work/jwc.config.json" run "$wasm" -- /from-config
    "$cli" --config "$work/jwc.config.json" run -Djava.home=/explicit "$wasm" -- /explicit
    root="$work/root-$version"
    mkdir -p "$root$guest"
    "$cli" run --allow-dir "$root::/" "$wasm" -- "$guest" original
    grep -q 'key="location" value="original"' "$root/.systemPrefs/prefs.xml"
    test ! -e "$root$guest/.systemPrefs"
    "$cli" run --allow-dir "$root::/" "-Djava.home=$guest" "$wasm" -- "$guest" override
    grep -q 'key="location" value="override"' "$root$guest/.systemPrefs/prefs.xml"
    echo "PASS JavaHomeProbe (Java $version)"
done
