#!/usr/bin/env bash
# Pass compiler binaries in baseline-to-optimized order. The runtime stays fixed.
set -euo pipefail
cd "$(dirname "$0")/.."
runtime=${JAVAWC_CLI:-target/debug/javawc-cli}
if (( $# == 0 )); then set -- "$runtime"; fi
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
javac -Xlint:-options --release 8 -d "$dir/lib" tests/fixtures/dispatch/Cell.java
jar cf "$dir/cell.jar" -C "$dir/lib" .
cat >"$dir/Timed.java" <<'JAVA'
import dispatch.Cell;
public class Timed {
    public static void main(String[] args) {
        DispatchProbe.Signed s = new DispatchProbe.Signed();
        DispatchProbe.Unsigned u = new DispatchProbe.Unsigned();
        Cell[] cells = {s, u, new Cell(), new DispatchProbe.Observed()};
        int sum = 0;
        for (int pass = 0; pass < 10; pass++) {
            long start = System.nanoTime();
            for (int i = 0; i < 8192; i++)
                sum += DispatchProbe.update(cells[i & 3], i + pass);
            System.out.println(System.nanoTime() - start);
            start = System.nanoTime();
            for (int i = 0; i < 8192; i++)
                sum += DispatchProbe.decode((i & 1) == 0 ? s : u, i + pass);
            System.out.println(System.nanoTime() - start);
            start = System.nanoTime();
            for (int i = 0; i < 8192; i++)
                sum += DispatchProbe.link(cells[i & 3], s, u, i + pass);
            System.out.println(System.nanoTime() - start);
            start = System.nanoTime();
            for (int i = 0; i < 128; i++) sum += DispatchProbe.run(i - 64);
            System.out.println(System.nanoTime() - start);
        }
        System.out.println(sum);
        System.out.println(DispatchProbe.effects);
    }
}
JAVA
javac -Xlint:-options --release 8 -cp "$dir/cell.jar" -d "$dir/app" tests/fixtures/dispatch/DispatchProbe.java "$dir/Timed.java"
jar cfe "$dir/plain.jar" Timed -C "$dir/app" . -C "$dir/lib" .
python3 - "$dir" "$runtime" "$@" <<'PY'
from pathlib import Path
from statistics import median
from subprocess import check_output, run
import os
import sys

folder, runtime, *compilers = sys.argv[1:]
jar = Path(folder) / 'plain.jar'
ref = check_output([os.getenv('JAVAWC_REFERENCE_JAVA', 'java'), '-jar', jar], text=True).splitlines()
counts = (8192, 8192, 8192, 128)
samples = [[[] for _ in counts] for cli in compilers]
files = [jar.with_suffix(f'.{i}.wasm') for i in range(len(compilers))]
for cli, wasm in zip(compilers, files):
    run([cli, 'compile', '--java-version', '25', jar, '-o', wasm], check=True)
for order in (range(len(files)), reversed(range(len(files)))):
    for i in order:
        result = check_output([runtime, 'run', files[i]], text=True).splitlines()
        if len(result) != 10 * len(counts) + 2 or result[-2:] != ref[-2:]:
            raise SystemExit(f'{compilers[i]} expected {ref[-2:]}, got {result}')
        for j, count in enumerate(counts):
            samples[i][j].extend(int(v) / count for v in result[2 * len(counts) + j:-2:len(counts)])
print('compiler, bytes, update ns, decode ns, link ns, run ns')
for cli, wasm, groups in zip(compilers, files, samples):
    print(cli, wasm.stat().st_size, *(round(median(v), 2) for v in groups), sep=', ')
PY
