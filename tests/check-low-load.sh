#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Use an isolated checkout lock even when invoked through tools/low-load.
unset JAVAWC_LOW_LOAD_ROOT
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/tools"
cp tools/low-load tools/load-monitor.py "$work/tools/"
cd "$work"
export expected=$(python3 -c 'import os; print(min(4, len(os.sched_getaffinity(0))))')
tools/low-load bash -ec '
    [[ $CARGO_BUILD_JOBS == 1 && $RUST_TEST_THREADS == 1 && $RAYON_NUM_THREADS == "$expected" ]]
    [[ $(nproc) -eq "$expected" ]]
    [[ $(ps -o ni= -p $$) -ge 15 ]]
    [[ $(LC_ALL=C ionice -p $$) == idle* ]]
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
cpu=$(python3 -c 'import os; print(max(os.sched_getaffinity(0)))')
taskset -c "$cpu" tools/low-load bash -ec '
    [[ $(nproc) == 1 && $CARGO_BUILD_JOBS == 1 && $RAYON_NUM_THREADS == 1 ]]
'
printf 'exit 0\n' >probe.sh
tools/low-load env TEST_VALUE=private-value bash probe.sh
grep -q "cmd='probe.sh' start cpus=$expected" target/low-load.log
if grep -q 'private-value' target/low-load.log; then exit 1; fi
status=0
tools/low-load bash -c 'exit 42' || status=$?
[[ $status == 42 ]]
grep -q 'exit=42 maxrss_KiB=' target/low-load.log
grep -q 'MemAvailable_MiB=' target/low-load.log
if grep -q 'exit 42' target/low-load.log; then exit 1; fi
echo "PASS low-load affinity, priority, worker limits, locking and exit status"
