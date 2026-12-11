#!/usr/bin/env bash
set -euo pipefail

fixture=$(cd -- "$(dirname -- "$0")" && pwd)
output=$1
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT

javac --release 8 -parameters -d "$temp/classes" \
    "$fixture/PreparationVerificationProbe.java" "$fixture/ValidHandlerConsumer.java"
javac --release 8 -d "$temp/replacement" "$fixture/replacement/InvalidHandler.java"

resources="$temp/archive/handlerverification"
mkdir -p -- "$resources"
cp -- "$temp"/classes/handlerverification/PreparationVerificationProbe*.class "$resources/"
for name in MissingHandlerConsumer InvalidHandlerConsumer RejectedHandlerConsumer ValidHandlerConsumer ValidHandler; do
    cp -- "$temp/classes/handlerverification/$name.class" "$resources/$name.bin"
done
cp -- "$temp/replacement/handlerverification/InvalidHandler.class" "$resources/InvalidHandler.bin"
jar cfe "$output" handlerverification.PreparationVerificationProbe -C "$temp/archive" .
