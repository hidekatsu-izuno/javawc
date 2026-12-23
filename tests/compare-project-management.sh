#!/usr/bin/env bash
# Requires Maven and a cached maven-dependency-plugin for the offline reference.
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
  "project":{"name":"example"},
  "build":{"repositories":["repo"]},
  "dependencyManagement":{
    "test:common":"3",
    "test:bom":{"type":"pom","version":"1"}
  },
  "dependencies":{"test:first":{"exclusions":["test:excluded"]},"test:last":"1"}
}
JSON
dependency() {
    local version=""
    if [[ -n "$2" ]]; then version="<version>$2</version>"; fi
    echo "<dependency><groupId>test</groupId><artifactId>$1</artifactId>$version${3:-}</dependency>"
}
module() {
    local name=$1 v=$2 dir=repo/test/$1/$2
    mkdir -p "$dir"
    local file="$dir/$name-$v.pom"
    echo "<project><modelVersion>4.0.0</modelVersion><groupId>test</groupId><artifactId>$name</artifactId><version>$v</version>$3</project>" >"$file"
    if [[ $name != bom ]]; then jar cf "$dir/$name-$v.jar" "$file"; fi
}
module bom 1 "<packaging>pom</packaging><dependencyManagement><dependencies>$(dependency first 1)$(dependency common 2)</dependencies></dependencyManagement>"
module first 1 "<dependencies>$(dependency common 1)$(dependency excluded 1)$(dependency optional 1 '<optional>true</optional>')$(dependency shared 1)</dependencies>"
module last 1 "<dependencies>$(dependency shared 2)</dependencies>"
module common 3 ''
module shared 1 ''
cat >pom.xml <<XML
<project><modelVersion>4.0.0</modelVersion><groupId>test</groupId><artifactId>example</artifactId><version>1</version>
<dependencyManagement><dependencies>
$(dependency common 3)
$(dependency bom 1 '<type>pom</type><scope>import</scope>')
</dependencies></dependencyManagement>
<dependencies>
$(dependency first '' '<exclusions><exclusion><groupId>test</groupId><artifactId>excluded</artifactId></exclusion></exclusions>')
$(dependency last 1)
</dependencies></project>
XML
mvn -o -q -Dmaven.repo.local="$PWD/repo" -Dmaven.repo.local.tail="$HOME/.m2/repository" \
    org.apache.maven.plugins:maven-dependency-plugin:3.11.0:build-classpath -Dmdep.outputFile=classpath
tr ':' '\n' <classpath | awk -F/ '{print $NF}' >expected
cat expected
"$cli" jar --offline
python3 - <<'PY'
import json, pathlib
files = [x['path'].split('/')[-1] for x in json.load(open('unjw.lock'))['classpath'] if x['runtime']]
pathlib.Path('actual').write_text(''.join(f+'\n' for f in files))
PY
diff -u expected actual
cp unjw.lock original
mkdir moved
mv src repo unjw.config.json unjw.lock moved/
cd moved
"$cli" jar --offline --locked
cmp ../original unjw.lock
mv repo/test/first/1/first-1.jar missing.jar
mv repo/test/common/3/common-3.pom missing.pom
if "$cli" jar --offline --locked 2>error; then exit 1; fi
grep -Fq 'first-1.jar' error
grep -Fq 'common-3.pom' error
cmp ../original unjw.lock
echo 'Maven BOM, managed overrides, exclusions, dependency order and portable lock passed'
