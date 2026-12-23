#!/usr/bin/env bash
# Resolve a local Maven repository without Java sources, a JDK or network access.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=$PWD/target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
export XDG_CACHE_HOME="$work/cache"
mkdir app
cd app
artifact() {
    local a=$1 v=$2 dir="repo/org/demo/$1/$2"
    mkdir -p "$dir"
    echo "<project><modelVersion>4.0.0</modelVersion><groupId>org.demo</groupId><artifactId>$a</artifactId><version>$v</version>${3:-}</project>" >"$dir/$a-$v.pom"
    printf '%s\n' "$a:$v" >"$dir/$a-$v.jar"
}
dependency() {
    echo "<dependency><groupId>org.demo</groupId><artifactId>$1</artifactId><version>$2</version></dependency>"
}
for a in core extra managed check processor scoped; do artifact "$a" 1; done
artifact core 2
artifact bom 1 "<packaging>pom</packaging><dependencyManagement><dependencies>$(dependency managed 1)</dependencies></dependencyManagement>"
artifact lib 1.10 "<dependencies>$(dependency extra 1)</dependencies>"
artifact lib 2
cat >repo/org/demo/lib/maven-metadata.xml <<'XML'
<metadata><versioning><release>1.10</release><versions><version>1.10</version><version>2</version></versions></versioning></metadata>
XML
cat >jwc.config.json <<'JSON'
{
  "project": {"name":"demo"},
  "dependencies": {
    "org.demo:scoped":{"version":"1","scope":"test"},
    "org.demo:core":{"version":"1","scope":"runtime","exclusions":["org.demo:ignored"]}
  },
  "dependencyManagement":{"org.demo:bom":{"type":"pom","version":"1"}},
  "devDependencies":{"org.demo:processor":{"version":"1","processors":["demo.Processor"]}},
  "build":{"repositories":["repo"]}
}
JSON
cp jwc.config.json original
reject() {
    if "$cli" "$@" >out 2>err; then
        echo "unexpected success: $*" >&2
        exit 1
    fi
}
reject install --locked --offline
"$cli" install --offline
cmp original jwc.config.json
test ! -d build
grep -q 'processor-1.jar' jwc.processors.lock
grep -q 'scoped-1.jar' jwc.test.lock
if grep -Eq '(scoped|processor)-1.jar' jwc.lock; then exit 1; fi
"$cli" install --offline --locked
cd ..
"$cli" --config app/jwc.config.json install --offline org.demo:managed
"$cli" install --config=app/jwc.config.json org.demo:lib --offline
test ! -f jwc.lock
cd app
grep -q 'extra-1.jar' jwc.lock
grep -q 'managed-1.jar' jwc.lock
"$cli" install --offline org.demo:core:2
"$cli" install --offline --dev org.demo:check:1
grep -q 'check-1.jar' jwc.test.lock
if grep -q 'check-1.jar' jwc.lock; then exit 1; fi
python3 - <<'PY'
import json
d = json.load(open("jwc.config.json"))["dependencies"]
assert list(d) == ["org.demo:scoped", "org.demo:core", "org.demo:managed", "org.demo:lib"]
assert d["org.demo:core"] == dict(version="2", scope="runtime", exclusions=["org.demo:ignored"])
assert d["org.demo:managed"] == {}
assert d["org.demo:lib"] == "1.10"
PY
cp jwc.config.json before
"$cli" install --offline org.demo:lib
cmp before jwc.config.json
sha256sum jwc.config.json *.lock >before.sha
reject install --offline missing
reject install --offline org.demo:missing:1
reject install --offline org.demo:missing
reject install --offline --locked org.demo:lib:2
reject uninstall --offline org.demo:extra
reject uninstall
reject install --offline ../bad:entry:1
echo changed >repo/org/demo/processor/1/processor-1.jar
reject install --offline org.demo:lib:2
grep -q 'checksum mismatch' err
sha256sum -c before.sha
artifact processor 1
"$cli" uninstall --offline --dev org.demo:check
"$cli" uninstall --offline org.demo:lib
"$cli" install --offline --locked
if grep -Eq '(lib-1.10|extra-1|check-1).jar' jwc.lock jwc.test.lock; then exit 1; fi
test -f repo/org/demo/lib/1.10/lib-1.10.jar
test -f repo/org/demo/extra/1/extra-1.jar
"$cli" install --offline 'org.demo:lib:[1,2)'
grep -q 'lib-1.10.jar' jwc.lock
echo 'PASS Maven install, update, uninstall, dependency scopes and rollback'
