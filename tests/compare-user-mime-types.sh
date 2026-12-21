#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
java=${JAVAWC_REFERENCE_JAVA:-java}
version=$("$java" -XshowSettings:properties -version 2>&1 |
    awk '/java.specification.version =/ { sub(/^1\./, "", $3); print $3 }')
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/UserMimeTypesProbe.java
jar cfe "$work/app.jar" UserMimeTypesProbe -C "$work/classes" .
mkdir -p "$work/reference/other" "$work/private"
cat >"$work/reference/.mime.types" <<'MIME'
# The user's table takes precedence over standard extensions.
Application/X-User txt custom
text/later custom
type="text/x-named" desc="test type" exts="alias, second"
text/x-continued next \
    more # trailing comment
application/x-compound tar.gz
text/x-case Case
not/a/type invalid
MIME
cp "$work/reference/.mime.types" "$work/reference/other/.mime.types"
echo 'text/initial location' >>"$work/reference/.mime.types"
echo 'text/changed location' >>"$work/reference/other/.mime.types"
cp -R "$work/reference" "$work/guest"
"$java" -Duser.home="$work/reference" -jar "$work/app.jar" >"$work/expected"
"$cli" run --java-version "$version" -Duser.home=/home/test --allow-dir "$work/guest::/home/test" "$work/app.jar" >"$work/actual"
diff -u "$work/expected" "$work/actual"
echo 'application/x-private javawcprivate' >"$work/private/.mime.types"
"$cli" run --java-version "$version" -Duser.home="$work/private" "$work/app.jar" -- private >"$work/actual"
grep -qx 'javawcprivate=null' "$work/actual"
mkdir "$work/linked"
ln -s ../private/.mime.types "$work/linked/.mime.types"
"$cli" run --java-version "$version" -Duser.home=/home/test --allow-dir "$work/linked::/home/test" "$work/app.jar" -- private >"$work/actual"
grep -qx 'javawcprivate=null' "$work/actual"
echo "PASS UserMimeTypesProbe (Java $version)"
