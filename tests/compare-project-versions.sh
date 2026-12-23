#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli="$PWD/target/debug/unjw"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
mkdir -p src/main/java
echo 'public class Example {}' >src/main/java/Example.java
cat >unjw.config.json <<'JSON'
{
  "project":{"name":"versions"},
  "build":{"repositories":["repo"]},
  "dependencies":{
    "demo:first":"[1]",
    "demo:second":"1",
    "demo:preview":{"version":"2-SNAPSHOT","classifier":"tests"}
  }
}
JSON
make_module() {
    local name=$1 version=$2 requirement=$3 base=repo/demo/$1/$2
    mkdir -p "$base"
    local pom="$base/$name-$version.pom"
    echo "<project><modelVersion>4.0.0</modelVersion><groupId>demo</groupId><artifactId>$name</artifactId><version>$version</version>" >"$pom"
    if [[ -n "$requirement" ]]; then
        echo "<dependencies><dependency><groupId>demo</groupId><artifactId>lib</artifactId><version>$requirement</version></dependency></dependencies>" >>"$pom"
    fi
    echo '</project>' >>"$pom"
    if [[ $version != 1.11 ]]; then jar cf "$base/$name-$version.jar" "$pom"; fi
}
make_module first 1 '[1,2)'
make_module second 1 '(,1.10],[2,3)'
make_module lib 1.10 ''
make_module lib 1.11 ''
cat >repo/demo/lib/maven-metadata.xml <<'XML'
<metadata><versioning><versions>
<version>1.10</version><version>1.11</version><version>1.9</version><version>2</version>
<version>1.10-rc1</version><version>1.10-SNAPSHOT</version>
</versions></versioning></metadata>
XML
make_module preview 2-SNAPSHOT ''
base=repo/demo/preview/2-SNAPSHOT
mv "$base/preview-2-SNAPSHOT.pom" "$base/preview-2-20261201.080000-1.pom"
mv "$base/preview-2-SNAPSHOT.jar" "$base/preview-2-20261202.090000-2-tests.jar"
cat >"$base/maven-metadata.xml" <<'XML'
<metadata><versioning>
<snapshot><timestamp>20261201.080000</timestamp><buildNumber>1</buildNumber></snapshot>
<snapshotVersions>
<snapshotVersion><extension>jar</extension><value>2-20261201.080000-1</value></snapshotVersion>
<snapshotVersion><extension>jar</extension><classifier>tests</classifier><value>2-20261202.090000-2</value></snapshotVersion>
</snapshotVersions></versioning></metadata>
XML
"$cli" jar --offline
grep -Fq 'lib-1.10.jar' unjw.lock
if grep -Fq 'lib-1.11' unjw.lock; then exit 1; fi
grep -Fq 'preview-2-20261201.080000-1.pom' unjw.lock
grep -Fq 'preview-2-20261202.090000-2-tests.jar' unjw.lock
cp unjw.lock original
mv repo/demo/lib/maven-metadata.xml metadata
mv "$base/maven-metadata.xml" snapshot
"$cli" jar --offline --locked
cmp original unjw.lock
sed -i 's/\[1\]/[2,1]/' unjw.config.json
if "$cli" jar --offline 2>err; then exit 1; fi
grep -Fq 'reversed version range' err
cmp original unjw.lock
echo 'Maven version ranges, timestamped snapshots and offline pins passed'
