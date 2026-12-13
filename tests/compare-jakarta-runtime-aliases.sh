#!/usr/bin/env bash
# Use the declaration inventory only for names. No API classes go into the JAR.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
JAVAWC_API_OUTPUT="$work/classes" cargo test --locked --lib export_jakarta_declarations -- --ignored
mapfile -t names < <(cd "$work/classes" && find jakarta -name '*.class' |
    sed 's/\.class$//;s|/|.|g' | LC_ALL=C sort)
(( ${#names[@]} > 0 ))
# Compile class literals against name-only stubs, including nested binary names.
# Keep the stubs out of the deployment so only the runtime can resolve them.
# Package-private provider implementations can only be looked up reflectively here.
(cd "$work/classes" && find jakarta -name '*.class' -print0 | xargs -0 javap) |
    awk '/^public / { sub(/<.*/, ""); for (i=1;i<NF;i++) if ($i=="class" || $i=="interface") print $(i+1) }' \
    >"$work/public"
declare -A accessible=()
while read -r name; do accessible[$name]=1; done <"$work/public"
(( ${#accessible[@]} > 0 ))
mkdir "$work/stubs"
for name in "${names[@]}"; do
    [[ -n ${accessible[$name]:-} ]] || continue
    legacy=javax.${name#jakarta.}
    dir="$work/stubs/${legacy%.*}"
    mkdir -p "$dir"
    printf 'package %s; public class %s {}\n' "${legacy%.*}" "${legacy##*.}" \
        >"$dir/${legacy##*.}.java"
done
{
    echo 'class LegacyLiterals {'
    for suffix in '' '[]'; do
        field=types
        if [[ -n $suffix ]]; then field=arrays; fi
        echo "static final Class<?>[] $field = {"
        for name in "${names[@]}"; do
            if [[ -z ${accessible[$name]:-} ]]; then
                echo 'null,'
                continue
            fi
            printf 'javax.%s%s.class,\n' "${name#jakarta.}" "$suffix"
        done
        echo '};'
    done
    echo '}'
} >"$work/LegacyLiterals.java"
javac --release 8 -Xlint:-options -d "$work/probe" tests/fixtures/JakartaRuntimeAliases.java \
    "$work/LegacyLiterals.java" "$work"/stubs/*/*.java
jar cfe "$work/app.jar" JakartaRuntimeAliases -C "$work/probe" JakartaRuntimeAliases.class \
    -C "$work/probe" LegacyLiterals.class
for release in 8 11 17 21 25; do
    count=$("$cli" run --java-version "$release" "$work/app.jar" -- "${names[@]}")
    [[ $count == "${#names[@]}" ]]
    echo "PASS $count Jakarta runtime aliases (Java $release)"
done
