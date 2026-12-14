#!/usr/bin/env bash
# Compile once and compare runtime implementations on the exact same Wasm.
set -euo pipefail
if (( $# == 0 )); then set -- "${JAVAWC_CLI:-target/release/javawc-cli}"; fi
python3 - "$@" <<'PY'
from pathlib import Path
from statistics import median
from subprocess import check_output, run
from tempfile import TemporaryDirectory
import os
import sys

runtimes = sys.argv[1:]
with TemporaryDirectory() as work:
    base = Path(work)
    src = base / 'Sort.java'
    jar = base / 'sort.jar'
    wasm = base / 'sort.wasm'
    src.write_text("""
import java.util.Arrays;
public class Sort {
    public static void main(String[] args) {
        int[] input = new int[4096], scratch = new int[input.length];
        int seed = 12345;
        for (int i = 0; i < input.length; i++)
            input[i] = seed = seed * 1664525 + 1013904223;
        int sum = 0;
        for (int round = 0; round < 10; round++) {
            long start = System.nanoTime();
            for (int i = 0; i < 50; i++) {
                System.arraycopy(input, 0, scratch, 0, input.length);
                Arrays.sort(scratch);
                sum += scratch[i * 79];
            }
            System.out.println(System.nanoTime() - start);
        }
        System.out.println(sum);
        System.out.println(Arrays.hashCode(scratch));
    }
}
""")
    run(['javac', '--release', '8', '-Xlint:-options', src], check=True)
    run(['jar', 'cfe', jar, 'Sort', '-C', base, 'Sort.class'], check=True)
    ref = check_output([os.getenv('JAVAWC_REFERENCE_JAVA', 'java'), '-jar', jar], text=True).splitlines()
    run([os.getenv('JAVAWC_CLI', runtimes[-1]), 'compile', '--java-version', '25', jar, '-o', wasm], check=True)
    samples = [[] for _ in runtimes]
    for order in (range(len(runtimes)), reversed(range(len(runtimes)))):
        for i in order:
            rows = check_output([runtimes[i], 'run', wasm], text=True).splitlines()
            if len(rows) != 12 or rows[-2:] != ref[-2:]:
                raise SystemExit(f'{runtimes[i]} expected {ref[-2:]}, got {rows}')
            samples[i].extend(int(ns) / 50 for ns in rows[2:10])
    for cli, values in zip(runtimes, samples):
        print(cli, 'median ns/op', median(values), 'checksums', *ref[-2:])
PY
