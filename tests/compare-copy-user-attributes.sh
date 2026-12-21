#!/usr/bin/env bash
# Linux filesystems with user xattrs. Exercise the EXDEV fallback when available.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
other=
trap 'rm -rf "$work" ${other:+"$other"}' EXIT
mkdir "$work/ref" "$work/guest"
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/CopyUserAttributesProbe.java
jar cfe "$work/app.jar" CopyUserAttributesProbe -C "$work/classes" .
ref=("$work/ref")
guest=(/data)
dirs=(--allow-dir "$work/guest::/data")
if [[ -w /dev/shm && $(stat -c %d /dev/shm) != $(stat -c %d "$work") ]]; then
    other=$(mktemp -d /dev/shm/javawc-attributes.XXXXXXXX)
    mkdir "$other/ref" "$other/guest"
    ref+=("$other/ref")
    guest+=(/other)
    dirs+=(--allow-dir "$other/guest::/other")
fi
java -jar "$work/app.jar" "${ref[@]}" >"$work/expected"
target/debug/javawc-cli run --java-version 25 "${dirs[@]}" "$work/app.jar" -- "${guest[@]}" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo "PASS user attributes on copy (${#guest[@]} mounts)"
