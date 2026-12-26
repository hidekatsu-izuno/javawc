#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
drivers=(h2 hsqldb)
jars=("$repo/com/h2database/h2/2.5.252/h2-2.5.252.jar" "$repo/org/hsqldb/hsqldb/2.7.4/hsqldb-2.7.4.jar")
for jar in "${jars[@]}"; do
    [[ -f $jar ]] || { echo "Missing JDBC driver: $jar" >&2; exit 1; }
done
java tests/fixtures/GenerateRowSetAdapters.java --jdbc >"$work/Adapters.java"
javac --release 8 -Xlint:-options -d "$work/classes" "$work/Adapters.java" tests/fixtures/RowSetJdbcProbe.java
jar cfe "$work/test.jar" RowSetJdbcProbe -C "$work/classes" .
javac -d "$work" tests/fixtures/{RowSetJdbcHost,RowSetCompositeKeyProbe}.java
cat >"$work/expected" <<'EOF'
1,2 conflict
row 1 status 2
column 1 null
A null
column 2 null
B null
resolution java.sql.SQLException
1,3 accepted
4,2 accepted
4,3 accepted
direct insert 3
EOF
for i in "${!drivers[@]}"; do
    java -cp "$work:${jars[i]}" RowSetCompositeKeyProbe "jdbc:${drivers[i]}:mem:keys" >"$work/reference"
    diff -u "$work/expected" "$work/reference"
    echo "PASS OpenJDK RowSetCompositeKeyProbe ${drivers[i]}"
done
if (($# == 0)); then set -- 8 11 17 21 25; fi
for version in "$@"; do
    target/debug/unjw wasm --java-version "$version" "$work/test.jar" -o "$work/test.wasm"
    for i in "${!drivers[@]}"; do
        timeout 600s java -cp "$work:${jars[i]}" RowSetJdbcHost "${drivers[i]}" target/debug/unjw "$work/test.wasm"
        echo "PASS RowSetJdbcProbe Java $version ${drivers[i]}"
    done
done
