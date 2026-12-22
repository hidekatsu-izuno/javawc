#!/usr/bin/env bash
# Explicit online smoke test. Use a fresh cache and a real Maven Central artifact.
set -euo pipefail
cd "$(dirname "$0")/.."
cli="$PWD/target/debug/jwc-cli"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
export XDG_CACHE_HOME="$work/cache"
mkdir -p src/main/java
cat >jwc.config.json <<'JSON'
{
  "project":{"name":"central"},
  "dependencies":{"org.reactivestreams:reactive-streams":"1.0.4"}
}
JSON
echo 'public interface Example extends org.reactivestreams.Publisher<String> {}' >src/main/java/Example.java
"$cli" jar
grep -Fq 'https://repo.maven.apache.org/maven2' jwc.lock
test -s build/lib/0/reactive-streams-1.0.4.jar
cp build/central.jar first.jar
"$cli" jar --locked --offline
cmp first.jar build/central.jar
echo 'Maven Central download and locked offline rebuild passed'
