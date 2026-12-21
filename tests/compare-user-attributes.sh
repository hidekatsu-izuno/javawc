#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/UserAttributesProbe.java
jar cfe "$work/app.jar" UserAttributesProbe -C "$work/classes" .
mkdir "$work/ref" "$work/out"
(cd "$work/ref" && "$java" -jar ../app.jar) >"$work/reference"
"$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" >"$work/actual"
diff -u "$work/reference" "$work/actual"
# The guest can see the link but has no preopen for its target.
touch "$work/private"
ln -s ../private "$work/out/outside"
"$cli" run --java-version "$version" --allow-dir "$work/out::." "$work/app.jar" -- outside >"$work/access"
grep -qx 'outside denied' "$work/access"
# Inspect persisted metadata independently of both Java implementations.
python3 - "$work/out/file" "$work/private" <<'CHECK'
import os, sys
assert os.getxattr(sys.argv[1], "user.test") == bytes([20, 30])
assert os.getxattr(sys.argv[1], "user.名前") == bytes([2, 3])
assert os.getxattr(sys.argv[1], "user.empty") == b''
assert "user.outside" not in os.listxattr(sys.argv[2])
CHECK
echo "PASS UserAttributesProbe (Java $version)"
