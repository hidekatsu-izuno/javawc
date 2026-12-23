#!/usr/bin/env bash
# Exercise Maven metadata refresh without a network connection or a JDK.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$PWD/target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
artifact() {
    local base=repo/demo/$1/$2/$1-${3:-$2}
    mkdir -p "$(dirname "$base")"
    echo "<project><groupId>demo</groupId><artifactId>$1</artifactId><version>$2</version></project>" >"$base.pom"
    echo "$base" >"$base.jar"
}
metadata() {
    echo "<metadata><versioning><release>$2</release><versions><version>$2</version></versions></versioning></metadata>" >"repo/demo/$1/maven-metadata.xml"
}
snapshot() {
    local stamp="20261201.01000$1"
    artifact snap 1-SNAPSHOT "1-$stamp-$1"
    echo "<metadata><versioning><snapshot><timestamp>$stamp</timestamp><buildNumber>$1</buildNumber></snapshot></versioning></metadata>" >repo/demo/snap/1-SNAPSHOT/maven-metadata.xml
}
reject() {
    if "$cli" "$@" >out 2>err; then echo "unexpected success: $*" >&2; exit 1; fi
}
for a in api managed test ranged; do
    artifact "$a" 1.9
    metadata "$a" 1.9
done
snapshot 1
cat >jwc.config.json <<'JSON'
{
  "dependencies": {
    "demo:api": {"version":"1.9", "scope":"runtime", "exclusions":["demo:ignored"]},
    "demo:managed":{},
    "demo:ranged":"[1,2)",
    "demo:snap":"1-SNAPSHOT"
  },
  "dependencyManagement":{"demo:managed":"1.9"},
  "devDependencies":{"demo:test":"1.9"},
  "build":{"repositories":["repo"]}
}
JSON
"$cli" install --offline
"$cli" outdated --offline | grep 'No updates found'
snapshot 2
for a in api managed test ranged; do
    metadata "$a" 1.10
    if [[ "$a" != api ]]; then artifact "$a" 1.10; fi
done
sha256sum jwc.config.json *.lock >orig
"$cli" --config jwc.config.json outdated --offline >report
cat report
for a in api managed test ranged snap; do grep -q "^demo:$a" report; done
grep -q $'demo:api\t1.9\t1.10' report
grep -q '1-20261201.010002-2' report
reject update --offline demo:missing
reject outdated demo:missing --offline
reject update --offline --locked
reject update --offline demo:api
grep -q 'missing Maven artifact' err
sha256sum -c orig
artifact api 1.10
"$cli" update --config=jwc.config.json --offline demo:api
grep -q 'api-1.10.jar' jwc.lock
grep -q 'test-1.9.jar' jwc.test.lock
grep -q 'ranged-1.9.jar' jwc.lock
grep -q '1-20261201.010001-1' jwc.lock
"$cli" outdated --dev --offline >report
grep -q '^demo:test' report
if grep -q '^demo:managed' report; then exit 1; fi
"$cli" update --dev --offline
grep -q 'test-1.10.jar' jwc.test.lock
grep -q 'managed-1.9.jar' jwc.lock
"$cli" update --offline
for file in jwc.lock jwc.test.lock; do
    grep -q 'ranged-1.10.jar' "$file"
    grep -q 'managed-1.10.jar' "$file"
    grep -q '1-20261201.010002-2.jar' "$file"
done
python3 - <<'PY'
import json
d=json.load(open("jwc.config.json"))
deps=d["dependencies"]
assert list(deps)==["demo:api","demo:managed","demo:ranged","demo:snap"]
assert deps["demo:api"]==dict(version="1.10", scope="runtime", exclusions=["demo:ignored"])
assert deps["demo:ranged"]=="[1,2)" and deps["demo:snap"]=="1-SNAPSHOT"
assert deps["demo:managed"]=={} and d["dependencyManagement"]["demo:managed"]=="1.10"
PY
metadata api 1.9
"$cli" outdated --offline | grep 'No updates found'
sha256sum jwc.config.json *.lock >orig
"$cli" update --offline
"$cli" install --offline --locked
sha256sum -c orig
# The long project filename is edited in place. A release in a newer major
# is visible to outdated but requires --latest to install.
mv jwc.config.json javawc.config.json
for a in api ranged; do
    artifact "$a" 1.11
    artifact "$a" 2.0
    echo '<metadata><versioning><release>2.0</release><versions><version>1.10</version><version>1.11</version><version>2.0</version></versions></versioning></metadata>' >"repo/demo/$a/maven-metadata.xml"
done
"$cli" outdated --offline demo:api >report
grep -q $'demo:api\t1.10\t1.11' report
grep -q 'available with --latest' report
"$cli" update --offline
grep -q 'api-1.11.jar' jwc.lock
grep -q 'ranged-1.11.jar' jwc.lock
grep -q '"version": "1.11"' javawc.config.json
sha256sum javawc.config.json *.lock >orig
"$cli" outdated --latest --offline demo:api >report
grep -q $'demo:api\t1.11\t2.0' report
sha256sum -c orig
"$cli" update --latest --offline demo:api
grep -q 'api-2.0.jar' jwc.lock
grep -q 'ranged-1.11.jar' jwc.lock
"$cli" update --latest --offline demo:ranged
grep -q 'ranged-2.0.jar' jwc.lock
test ! -e jwc.config.json
python3 - <<'PY2'
import json
d=json.load(open('javawc.config.json'))['dependencies']
assert d['demo:api']==dict(version="2.0",scope="runtime",exclusions=["demo:ignored"])
assert d['demo:ranged']=="2.0"
PY2
"$cli" install --offline --locked
echo "PASS Maven update and outdated"
