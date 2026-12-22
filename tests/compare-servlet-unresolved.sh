#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cat >"$work/reference" <<'REF'
#!/usr/bin/env bash
exec java -cp "$REFERENCE_CP" ServletReferenceServer "$BASE" "$4" --listeners
REF
chmod +x "$work/reference"
for ns in jakarta javax; do
    version=11.0.27
    if [[ $ns == javax ]]; then version=9.0.118; fi
    cp="$repo/org/apache/tomcat/embed/tomcat-embed-core/$version/tomcat-embed-core-$version.jar"
    if [[ $ns == javax ]]; then
        cp="${JAVAWC_TOMCAT9:-$cp}:$repo/javax/annotation/javax.annotation-api/1.2/javax.annotation-api-1.2.jar"
    else
        cp+=":$repo/jakarta/annotation/jakarta.annotation-api/3.0.0/jakarta.annotation-api-3.0.0.jar"
    fi
    root="$work/$ns"
    app="$root/app"
    mkdir -p "$app/WEB-INF/classes"
    sed "s/^import jakarta\\./import $ns./" tests/fixtures/ServletUnresolvedResource.java >"$root/ServletUnresolvedResource.java"
    javac --release 17 -cp "$cp" -d "$app/WEB-INF/classes" "$root/ServletUnresolvedResource.java"
    javac --release 17 -cp "$cp" -d "$root/ref" tests/fixtures/ServletReferenceServer.java
    echo '<web-app/>' >"$app/WEB-INF/web.xml"
    jar cf "$root/app.war" -C "$app" .
    for path in plain explicit db; do
        echo "$ns $path"
        if ! BASE="$root/tomcat-$path" REFERENCE_CP="$root/ref:$cp" python3 tests/fixtures/serve_injection.py "$work/reference" "$root/app.war" "/$path" >"$root/out" 2>&1; then
            grep -oE 'RuntimeError: .{0,30}|NameNotFoundException.{0,140}|NamingException.{0,150}' "$root/out" || { head -c 400 "$root/out"; exit 1; }
        else
            cat "$root/out"
        fi
    done
done
