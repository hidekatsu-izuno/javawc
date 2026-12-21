#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
limit=$(cat /proc/sys/fs/inotify/max_queued_events)
if (( limit < 1 || limit > 65536 )); then
    echo "SKIP kernel queue limit $limit outside bounded test range" >&2
    exit 77
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"
javac --release 8 -Xlint:-options -d "$work/classes" tests/fixtures/WatchOverflowProbe.java
jar cfe "$work/app.jar" WatchOverflowProbe -C "$work/classes" .
timeout 90 "$cli" run --java-version 25 --allow-dir "$work/out::." "$work/app.jar" -- "$limit"
echo "PASS WatchOverflowProbe (Linux, kernel limit $limit)"
