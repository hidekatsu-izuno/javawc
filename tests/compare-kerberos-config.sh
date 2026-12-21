#!/usr/bin/env bash
# Exercise configuration precedence without using any host keytabs or keys.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=target/debug/javawc-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/etc" "$work/data" "$work/home"
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/KerberosConfigProbe.java
jar cfe "$work/app.jar" KerberosConfigProbe -C "$work/classes" .
printf '\005\002' >"$work/data/present"
printf '[libdefaults]\n default_keytab_name = FILE:/test/present\n' >"$work/etc/krb5.conf"
mounts=(--allow-dir "$work/etc::/etc" --allow-dir "$work/home::/jdk" --allow-dir "$work/data::/test")
for version in 8 11 17 21 25; do
    wasm="$work/config.wasm"
    "$cli" compile --java-version "$version" "$work/app.jar" -o "$wasm"
    subdir=conf/security
    if [[ $version == 8 ]]; then subdir=lib/security; fi
    mkdir -p "$work/home/$subdir"
    run=("$cli" run "${mounts[@]}" -Djava.home=/jdk -Duser.home=/missing)
    "${run[@]}" "$wasm" -- true
    "${run[@]}" -Djava.security.krb5.conf=/test/missing "$wasm" -- false
    # Empty files override lower-priority settings, as do files pointing outside mounts.
    : >"$work/home/$subdir/krb5.conf"
    "${run[@]}" "$wasm" -- false
    "${run[@]}" -Djava.security.krb5.conf=/etc/krb5.conf "$wasm" -- true
    printf '[libdefaults]\n default_keytab_name = FILE:%s/data/present\n' "$work" >"$work/home/$subdir/krb5.conf"
    "${run[@]}" "$wasm" -- false
    rm "$work/home/$subdir/krb5.conf"
    mkdir "$work/home/$subdir/krb5.conf"
    "${run[@]}" "$wasm" -- false
    rmdir "$work/home/$subdir/krb5.conf"
    echo "PASS KerberosConfigProbe (Java $version)"
done
