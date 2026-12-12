#!/usr/bin/env bash
# Compare a single binary WAR with an independent OpenJDK/Tomcat process.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
repo=${MAVEN_REPO_LOCAL:-$HOME/.m2/repository}
tomcat="$repo/org/apache/tomcat/embed/tomcat-embed-core/11.0.27/tomcat-embed-core-11.0.27.jar"
annotations="$repo/jakarta/annotation/jakarta.annotation-api/3.0.0/jakarta.annotation-api-3.0.0.jar"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/app/WEB-INF/classes" "$work/server" "$work/tomcat/webapps"
javac --release 17 -cp "$tomcat" -d "$work/server" tests/fixtures/ServletReferenceServer.java
if [[ ${1:-} == --libraries ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletLibraryProbe.java
    mkdir -p "$work/app/WEB-INF/lib/sub" "$work/app/WEB-INF/lib-provided"
    names=(Direct Nested Upper Provided Other Second)
    paths=(lib/direct.jar lib/sub/nested.jar lib/upper.JAR lib-provided/provided.jar lib/other.zip lib/second.jar)
    for name in "${names[@]}"; do
        echo "public class $name {}" >"$work/$name.java"
    done
    javac --release 17 -d "$work/deps" "$work"/*.java
    assets="$work/Direct/META-INF/resources/assets"
    mkdir -p "$assets/merged" "$assets/blocked" "$work/app/assets/merged" "$work/app/assets/folder"
    echo root >"$work/app/assets/shared.txt"
    echo visible >"$work/app/assets/merged/root.txt"
    echo file >"$work/app/assets/blocked"
    echo root >"$work/app/assets/folder/only.txt"
    echo jar >"$assets/shared.txt"
    echo jar >"$assets/merged/library.txt"
    echo child >"$assets/blocked/child.txt"
    echo library >"$assets/folder"
    echo space >"$assets/a b.txt"
    echo plus >"$assets/a+b.txt"
    echo percent >"$assets/literal%20.txt"
    echo semi >"$assets/a;b.txt"
    echo hash >"$assets/a#b.txt"
    echo query >"$assets/a?b.txt"
    for i in "${!names[@]}"; do
        name=${names[i]}
        mkdir -p "$work/$name/META-INF/resources"
        cp "$work/deps/$name.class" "$work/$name/"
        echo "$name" >"$work/$name/$name.txt"
        echo "web-$name" >"$work/$name/META-INF/resources/$name.txt"
        jar cf "$work/app/WEB-INF/${paths[i]}" -C "$work/$name" .
    done
elif [[ ${1:-} == --locales ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletRequestLocaleProbe.java
elif [[ ${1:-} == --parameters ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletParameterProbe.java
elif [[ ${1:-} == --unavailable ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletUnavailableProbe.java
    cp tests/fixtures/ServletUnavailableProbe.web.xml "$work/app/WEB-INF/web.xml"
elif [[ ${1:-} == --declare-roles || ${1:-} == --legacy-roles ]]; then
    javac --release 17 -cp "$tomcat:$annotations" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletDeclareRolesProbe.java
    cp tests/fixtures/ServletDeclareRolesProbe.web.xml "$work/app/WEB-INF/web.xml"
elif [[ ${1:-} == --jsp-descriptor ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletJspDescriptorProbe.java
    cp tests/fixtures/ServletJspDescriptorProbe.web.xml "$work/app/WEB-INF/web.xml"
    mkdir -p "$work/app/WEB-INF/lib" "$work/fragment/META-INF"
    cat >"$work/fragment/META-INF/web-fragment.xml" <<'XML'
<web-fragment xmlns="https://jakarta.ee/xml/ns/jakartaee" version="6.1">
  <jsp-config>
    <jsp-property-group><url-pattern>*.jspx</url-pattern></jsp-property-group>
  </jsp-config>
</web-fragment>
XML
    jar cf "$work/app/WEB-INF/lib/config.jar" -C "$work/fragment" .
elif [[ ${1:-} == --context-lookup ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletContextLookupProbe.java
    cp tests/fixtures/ServletContextLookupProbe.web.xml "$work/app/WEB-INF/web.xml"
elif [[ ${1:-} == --filter-bases ]]; then
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletFilterBaseProbe.java
    cp tests/fixtures/ServletFilterBaseProbe.web.xml "$work/app/WEB-INF/web.xml"
else
    javac --release 17 -cp "$tomcat" -d "$work/app/WEB-INF/classes" tests/fixtures/ServletCommittedErrorProbe.java
    cp tests/fixtures/ServletCommittedErrorProbe.web.xml "$work/app/WEB-INF/web.xml"
fi
jar cf "$work/app.war" -C "$work/app" .
if [[ ${1:-} == --libraries ]]; then
    "$cli" inspect --java-version 25 "$work/app.war" >"$work/report"
    grep '^Dependency ' "$work/report" | cut -d: -f1 | sort >"$work/dependencies"
    printf 'Dependency WEB-INF/lib/%s.jar\n' direct second >"$work/expected"
    diff -u "$work/expected" "$work/dependencies"
fi
compare_war() {
    local war=$1
    shift
    local flags=(--java-version 25)
    if [[ ${1:-} == --legacy-roles ]]; then flags+=(--no-javax-to-jakarta); fi
    "$cli" compile "${flags[@]}" "$war" -o "$work/app.wasm"
    "$cli" compile "${flags[@]}" --wasi-http-component "$war" -o "$work/app.component.wasm"
    python3 tests/fixtures/compare_servlet.py "$work" "$work/server:$tomcat:$annotations" "$cli" "$@"
}

if [[ ${1:-} == --legacy-roles ]]; then
    legacy="$repo/javax/annotation/javax.annotation-api/1.2/javax.annotation-api-1.2.jar"
    sed 's/^import jakarta.annotation.security/import javax.annotation.security/' \
        tests/fixtures/ServletDeclareRolesProbe.java >"$work/ServletDeclareRolesProbe.java"
    javac --release 17 -cp "$tomcat:$legacy" -d "$work/app/WEB-INF/classes" "$work/ServletDeclareRolesProbe.java"
    jar cf "$work/legacy.war" -C "$work/app" .
    # Compare remapping with Tomcat's Jakarta deployment, then disable
    # remapping and give both servers the same legacy annotations.
    compare_war "$work/legacy.war" --declare-roles
    mv "$work/legacy.war" "$work/app.war"
fi
compare_war "$work/app.war" "$@"
