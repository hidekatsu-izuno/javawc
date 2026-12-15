#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Run directly so the two commands contend as independent sessions.
unset JAVAWC_LOW_LOAD_ROOT
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tools/low-load bash -ec '
    [[ $CARGO_BUILD_JOBS == 1 && $RUST_TEST_THREADS == 1 && $RAYON_NUM_THREADS == 1 ]]
    [[ $(nproc) -le 2 ]]
    [[ $(ps -o ni= -p $$) -ge 10 ]]
    tools/low-load true
    touch "$1/ready"
    for i in {1..100}; do
        if [[ -f $1/release ]]; then exit 0; fi
        sleep 0.05
    done
    exit 1
' _ "$work" &
first=$!
for i in {1..100}; do
    if [[ -f $work/ready ]]; then break; fi
    sleep 0.05
done
test -f "$work/ready"
if flock -n "$PWD" true; then
    echo "missing checkout lock" >&2
    exit 1
fi
touch "$work/release"
wait "$first"
status=0
tools/low-load bash -c 'exit 42' || status=$?
[[ $status == 42 ]]
echo "PASS low-load affinity, priority, worker limits, locking and exit status"
