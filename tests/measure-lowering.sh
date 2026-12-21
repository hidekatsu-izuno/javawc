#!/usr/bin/env bash
# Compare the same JAR across compilers, keeping the execution engine fixed.
set -euo pipefail
cd "$(dirname "$0")/.."
runtime=${JAVAWC_CLI:-target/debug/javawc-cli}
if (( $# == 0 )); then set -- "$runtime"; fi
python3 - "${JAVAWC_REFERENCE_JAVA:-java}" "$runtime" "$@" <<'PY'
from pathlib import Path
from random import Random
from statistics import median
from subprocess import STDOUT, check_output, run
from tempfile import TemporaryDirectory
import os
import re
import sys

java, runtime, *compilers = sys.argv[1:]
props = check_output([java, '-XshowSettings:properties', '-version'], stderr=STDOUT, text=True)
version = re.search(r'java.specification.version = (?:1\.)?(\d+)', props)[1]
cases = {
    'charset-id-encode': (2000, 'return a.getBytes(cs)[0];'),
    'charset-id-decode': (2000, 'return new String(bytes, 0, bytes.length, cs).hashCode();'),
    'charset-after-aliases': (2000, 'return a.getBytes(cs)[0];'),
    'character-loop': (16, '''int sum = 0;
        for (int j = 0; j < 65536; j++) sum += Character.getType(0x4e00 + ((j + i) & 127));
        return sum;'''),
    'encoding-id': (2000, 'return a.getBytes("UTF-16LE")[0];'),
    'encoding-decode-name': (2000, 'return new String(bytes, 0, bytes.length, "UnicodeLittleUnmarked").hashCode();'),
    'encoding-alias': (2000, 'return a.getBytes("UnicodeLittleUnmarked")[0];'),
    'iterator-step': (32, '''int count = 0;
        for (Object o : list) if (o == null) count++;
        return count;'''),
    'fixed-integer-array': (10000, '''Integer[] x = new Integer[32];
        x[31] = i + 1000;
        x[0] = 0;
        x[0] = null;
        return x[0] == null ? x[31] : -1;'''),
    'integer-array': (32, '''Integer[] x = new Integer[4096];
        for (int j = 0; j < x.length; j++) if ((j & 3) != 0) x[j] = j + i + 1000;
        int result = 0;
        for (int j = x.length - 1; j >= 0; j--) if (x[j] != null) result += x[j];
        return result;'''),
    'character-array': (16, '''String[] x = new String[4096];
        for (int j = 0; j < x.length; j++) if ((j & 7) != 0) x[j] = String.valueOf((char)(j + i));
        int result = 0;
        for (int j = x.length - 1; j >= 0; j--) if (x[j] != null) result += x[j].charAt(0);
        return result;'''),
    'boxing': (200000, 'Integer x = i + 1000; return x.intValue();'),
    'hash-single': (200000, 'return a.hashCode() + i;'),
    'hash-short': (200000, 'return a.hashCode() + a.hashCode() + a.hashCode() + a.hashCode() + i;'),
    'hash-long': (1000, '''String s = keys[i & 1];
        return s.hashCode() + s.hashCode() + s.hashCode() + s.hashCode() + i;'''),
    'character': (20000, '''char c = (char)i;
        return String.valueOf(c).length() + String.valueOf(c).hashCode()
             + String.valueOf(c).charAt(0);'''),
    'join': (10000, 'return new StringBuilder().append(a).append(b).toString().hashCode();'),
    'constant': (200000, 'return i / 13 + i % -13 + i / -1 + i % 1;'),
    'enum-array': (64, 'return Key.scan(4096, Key.ENTRY_00, Key.ENTRY_01, Key.ENTRY_02) + i;'),
    'enum-length': (2000, 'return Key.values().length + Key.values()[63].ordinal();'),
    'enum-item': (2000, 'int index = i & 63; return Key.values()[index].ordinal();'),
    'environment-present': (500, 'return System.getenv("APP_TOKEN") != null ? i : -1;'),
    'partial-pair': (16, 'return publish(i, MASK);'),
    'reference-pair': (20000, 'return read(i, a, buffer);'),
    'pair-getters': (20000, 'Pair p = new Pair(i, i + 1);return p.getX() + p.getY();'),
    'scalar-pair': (20000, 'Pair p = new Pair(i, i + 1);return p.x + p.y;'),
    'local-overwrite': (20000, 'String value = a;' + 'value = b;value = a;' * 32
                        + 'value = b;return i + value.length();'),
    'scalar-array': (1024, '''byte[] data = new byte[8192];
        data[0] = (byte)(i * 31);
        return data[0] + data[1];'''),
    'temporary-element': (20000, 'return i + (new int[n])[0];'),
    'temporary-array': (20000, '''int[] x = new int[n];
        return x.length + new long[32].length + (new byte[128])[3];'''),
    'byte-add': (100, 'update(dst, src, src.length); return dst[7];'),
    'byte-copy': (100, 'update(dst, src, src.length); return dst[7];'),
    'prefix-regex': (2000, """return ((i & 1) == 0 ? "ERROR:123456789" : "INFO:123a")
        .matches("(?:WARN|ERROR|INFO):[0-9]+") ? 1 : 0;"""),
    'int-distinct': (5, 'return distinct(values);'),
    'int-duplicate': (5, 'return duplicates(values) ? 1 : 0;'),
    'int-early': (250, 'return duplicates(values) ? 1 : 0;'),
    'properties-shared': (25, '''load(valuesMap);
        return i * Integer.parseInt(valuesMap.getProperty("limit")) + valuesMap.getProperty("label").length();'''),
    'properties-alias': (25, '''java.util.Properties values = new java.util.Properties();
        java.util.Properties before = values;
        before.load(Measure.class.getResourceAsStream("/settings.properties"));
        java.util.Properties after = before;
        return i * readLimit(after) + values.getProperty("label").length();'''),
    'int-frequency': (5, 'return mostFrequentCount(values);'),
    'fixed-regex': (2000, """return ((i & 1) == 0 ? "AB-1234" : "AB-123z")
        .matches("[A-Z]{2}-[0-9]{4}") ? 1 : 0;"""),
    'lines-first': (10, 'return input.lines().findFirst().get().length();'),
    'lines-count': (10, 'return (int)input.lines().count();'),
    'date-format': (2000, """return DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSS")
        .format(stamp).hashCode();"""),
    'date-parse': (2000, 'return LocalDateTime.parse("2024-02-29T12:34:56.789", formatter).getNano();'),
    'decimal-float': (2000, '''return Float.floatToRawIntBits(BigDecimal.valueOf(i).floatValue())
            ^ (int) Double.doubleToRawLongBits(BigDecimal.valueOf(i).doubleValue());'''),
    'decimal-read': (2000, '''return BigDecimal.valueOf(i, n).signum()
        + BigDecimal.valueOf(i, n).scale() + (int)BigDecimal.valueOf(i).longValueExact();'''),
    'decimal-half-up': (5, 'return (int)sum(cents);'),
    'decimal-round': (5, 'return (int)sum(cents);'),
    'decimal-wide': (5, 'return (int)sum(cents);'),
    'decimal-sum': (5, 'return (int)sum(cents);'),
    'store-helper': (4096, '''String[] dst = values;
        for (int j = 0; j < dst.length; j++) put(dst, j, ((i + j) & 1) == 0 ? a : b);
        return dst[(i >>> 3) & 255] == a ? i : ~i;'''),
    'reference-store': (4096, '''String[] dst = values;
        for (int j = 0; j < dst.length; j++) dst[j] = ((i + j) & 1) == 0 ? a : b;
        return dst[(i >>> 3) & 255] == a ? i : ~i;'''),
    'loop-field': (2000, 'return sum(cfg, data) + i;'),
    'catch-types': (100000, '''try { return 100 / (i & 255); }
        catch (NullPointerException ex) { return -1; }
        catch (ArithmeticException ex) { return -2; }
        catch (RuntimeException ex) { return -3; }'''),
    'catch-edges': (1000000, '''try { return calculate(i); }
        catch (RuntimeException ex) { return -1; }'''),
    'unused-args': (2000000, 'return mix(i, 11L, 12, n, a, 2.25);'),
    'unused-result': (1000000, 'update(i, n); return state;'),
    'indexed-branch': (1000, 'return sum(values) + i;'),
    'indexed-helper': (1000, 'return sum(values) + i;'),
    'guard-combined': (2000000, '''if (n < 1) return -1;
        return Ops.combined(i, n);'''),
    'guard-wide': (2000000, '''long d = n;
        if (d < 1L) return -1;
        return (int) Ops.wide(((long)i << 33) + i, d);'''),
    'guard-helper': (2000000, '''if (n < 1) return -1;
        return Ops.quotient(i, n) + Ops.modulus(i, n);'''),
    'loop-guard': (2000, '''if (n <= 0 || a == null) return -1;
        int sum = 0;
        for (int j = 0; j < 256; j++) sum += (i + j) / n + a.length();
        return sum;'''),
    'guard': (200000, 'if (n <= 0) return -1; return i / n + i % n;'),
}
source = '''import java.math.BigDecimal;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
public class Measure {
    DECLARATION
    static int test(int i, int n, String a, String b) { BODY }
    public static void main(String[] args) {
        int sum = 0, state = 42;
        SETUP
        for (int j = 0; j < 8; j++) {
            long start = System.nanoTime();
            for (int k = 0; k < COUNT; k++) {
                state = state * 1664525 + 1013904223;
                sum += test(INPUT, (k & 255) + 1, "abc", "def");
            }
            System.out.println(System.nanoTime() - start);
        }
        System.out.println(sum);
    }
}'''
print('case', 'compiler', 'Wasm bytes', 'median ns/op', 'checksum', sep='\t')
available = [*cases, 'switch41', 'switch160', 'switch512', 'switch1024']
selected = os.environ.get('JAVAWC_MEASURE_CASES', '').split() or available
for label in selected:
    name, _, size = label.partition('@')
    if name not in available or ('@' in label and (
            name not in ('partial-pair', 'int-distinct', 'int-duplicate', 'int-frequency', 'int-early')
            or size not in (('0', '1', '7', '127', '1023') if name == 'partial-pair'
                            else ('0', '1', '8', '128', '1024')))):
        raise SystemExit(f'unknown measurement case: {label}')
for label in selected:
    name, _, size = label.partition('@')
    if name in ('lines-first', 'lines-count') and int(version) < 11:
        print(f'SKIP {name} (requires Java 11)')
        continue
    setup, arg = '', 'k'
    if name.startswith('switch'):
        count = 100000
        keys = Random(10).sample(range(-1000000000, 1000000000), int(name[6:]))
        setup = 'int[] keys = {' + ','.join(map(str, keys)) + '};'
        arg = 'keys[(state >>> 1) % keys.length]'
        body = 'switch (i) {' + ''.join(f'case {k}: return {i};' for i, k in enumerate(keys)) + 'default: return -1;}'
    else:
        count, body = cases[name]
    declaration = ''
    if name == 'hash-long':
        declaration = 'static String[] keys = new String[2];'
        setup = '''char[] units = new char[2048];
            for (int i=0; i<units.length; i++) units[i]=(char)(i+1);
            keys[0] = new String(units);
            units[0] = 'x';
            keys[1] = new String(units);'''
    if name in ('charset-id-encode', 'charset-id-decode', 'charset-after-aliases'):
        declaration = '''static java.nio.charset.Charset cs;
            static byte[] bytes;'''
        setup = '''cs = java.nio.charset.Charset.forName("UTF_16LE");
            bytes = new byte[] {97,0,98,0,99,0};'''
        if name == 'charset-after-aliases':
            setup += 'cs.aliases();'
    elif name == 'encoding-decode-name':
        declaration = 'static final byte[] bytes = {97,0,98,0,99,0};'
        setup = ''
    elif name == 'iterator-step':
        declaration = 'static final java.util.ArrayList<Object> list = new java.util.ArrayList<>();'
        setup = 'for (int j = 0; j < 4096; j++) list.add(j % 3 == 0 ? null : "abc");'
    elif name == 'loop-field':
        declaration = '''static final class Config {
            final int limit;
            Config(int limit) { this.limit = limit; }
        }
        static final Config cfg = new Config(11);
        static final int[] data = new int[1024];
        static int apply(int limit, int row) { return limit * row; }
        static int sum(Config config, int[] rows) {
            int s = 0;
            for (int j = 0; j < rows.length; j++) s += apply(config.limit, rows[j]);
            return s;
        }'''
        setup = 'for (int j = 0; j < data.length; j++) data[j] = j;'
    if name == 'catch-edges':
        declaration = '''static int calculate(int x) { return leaf(x) ^ 37; }
            static int leaf(int x) { return x * 31 + 7; }'''
    if name == 'unused-args':
        declaration = '''private static int mix(int x, long a, int b, int y, Object c, double d) {
            return x * 31 + y;
        }'''
    if name == 'unused-result':
        declaration = '''static int state;
        private static int update(int i, int n) {
            state = i + n;
            return n;
        }'''
    if name == 'store-helper':
        declaration = '''static final String[] values = new String[256];
            static void put(Object[] a, int i, Object value) { a[i] = value; }'''
    if name == 'reference-store':
        declaration = 'static final String[] values = new String[256];'
    if name in ('indexed-helper', 'indexed-branch'):
        declaration = '''static final int[] values = new int[1024];
            static final class Access {
                static int at(int[] a, int i) { return a[i]; }
            }
            static int sum(int[] a) {
                int sum = 0;
                for (int i = 0; i < a.length; i++) sum += Access.at(a, i);
                return sum;
            }'''
        if name == 'indexed-branch':
            declaration = declaration.replace('return a[i];',
                'if ((i & 1) == 0) return a[i] * 31 + i; return a[i] ^ 7;')
        setup = 'for (int j = 0; j < values.length; j++) values[j] = j * 17;'
    if name in ('guard-helper', 'guard-combined', 'guard-wide'):
        declaration = '''static final class Ops {
            static int combined(int x, int n) { return (x / n) * 31 + x % n; }
            static long wide(long x, long n) { return x % n - (x / n) * 17L; }
            static int quotient(int x, int n) { return x / n; }
            static int modulus(int x, int n) { return x % n; }
        }'''
    if name in ('int-distinct', 'int-duplicate', 'int-early'):
        declaration = '''static int[] values = new int[1024];
            static int distinct(int[] input) {
                java.util.Set<Integer> seen = new java.util.HashSet<>();
                for (int value : input) seen.add(value);
                return seen.size();
            }
            static boolean duplicates(int[] input) {
                java.util.Set<Integer> seen = new java.util.HashSet<>();
                for (int value : input) if (!seen.add(value)) return true;
                return false;
            }'''
        if name != 'int-early':
            setup = 'for (int i = 0; i < values.length; i++) values[i] = i - 130;'
    if name == 'reference-pair':
        declaration = '''static final int[] buffer = {7};
        static int read(int i, String a, int[] input) {
            View view = new View(a, input);
            return i + view.text.length() + view.data[0];
        }
        static final class View {
            final String text;
            final int[] data;
            View(String text, int[] data) { this.text = text; this.data = data; }
        }'''
    if name in ('scalar-pair', 'partial-pair', 'pair-getters'):
        declaration = '''static final class Pair {
            final int x, y;
            Pair(int x, int y) { this.x = x; this.y = y; }
        }'''
    if name == 'pair-getters':
        declaration = declaration[:-1] + '''
            int getX() { return x; }
            int getY() { return y; }
        }'''
    if name == 'partial-pair':
        body = body.replace('MASK', size or '127')
        declaration += '''
        static Pair last, other;
        static int publish(int seed, int mask) {
            int sum = seed;
            for (int i = 0; i < 16384; ++i) {
                Pair p = new Pair(i, i + seed);
                sum = 31 * sum + (p.x ^ p.y);
                if ((i & mask) == mask) {
                    if (p == last) return -17;
                    last = p;
                    other = p;
                }
            }
            return sum + last.x + other.y;
        }'''
    if name == 'properties-shared':
        declaration = '''private static final java.util.Properties valuesMap = new java.util.Properties();
        private static void load(java.util.Properties p) throws Exception {
            p.load(Measure.class.getResourceAsStream("/settings.properties"));
        }'''
    if name == 'properties-alias':
        declaration = '''private static int readLimit(java.util.Properties p) {
            return Integer.parseInt(p.getProperty("limit"));
        }'''
    if name == 'int-frequency':
        declaration = '''static int[] values = new int[1024];
            static int mostFrequentCount(int[] input) {
                java.util.Map<Integer, Integer> counts = new java.util.HashMap<>();
                int best = 0;
                for (int value : input) {
                    int count = counts.getOrDefault(value, 0) + 1;
                    counts.put(value, count);
                    if (count > best) best = count;
                }
                return best;
            }'''
        setup = 'for (int i = 0; i < values.length; i++) values[i] = i * 31 % 197 - 130;'
    if size and name != 'partial-pair':
        declaration = declaration.replace('new int[1024]', f'new int[{size}]')
        count = max(count, 4096 // max(1, int(size)))
    if name in ('lines-first', 'lines-count'):
        declaration = 'static String input;'
        setup = r'''StringBuilder lines = new StringBuilder();
            for (int j = 0; j < 4096; j++) lines.append("abcdefg\r\n");
            input = lines.toString();'''
    if name == 'date-format':
        declaration = 'static LocalDateTime stamp = LocalDateTime.of(2024, 2, 29, 12, 34, 56, 789000000);'
    if name == 'date-parse':
        declaration = """static DateTimeFormatter formatter = DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss.SSS");"""
    if name.startswith('byte-'):
        op = '+=' if name == 'byte-add' else '='
        declaration = '''static byte[] dst = new byte[8192], src = new byte[8192];
            static void update(byte[] a, byte[] b, int n) {
                for (int i = 0; i < n; i++) a[i] OP b[i];
            }'''.replace('OP', op)
        setup = 'for (int i = 0; i < src.length; i++) src[i] = (byte)i;'
    if name in ('decimal-sum', 'decimal-round', 'decimal-half-up', 'decimal-wide'):
        declaration = '''static int[] cents = new int[1024];
            static long sum(int[] values) {
                BigDecimal total = BigDecimal.valueOf(0, 2);
                for (int i = 0; i < values.length; i++)
                    total = total.add(BigDecimal.valueOf(values[i], 2));
                return total.scaleByPowerOfTen(2).longValueExact();
            }'''
        if name == 'decimal-wide':
            declaration = declaration.replace('int[]', 'long[]').replace('new int[', 'new long[')
        if name in ('decimal-round', 'decimal-half-up'):
            declaration = declaration.replace('values[i], 2)', '''values[i], 2)
                .multiply(BigDecimal.valueOf(107, 2)).setScale(2, java.math.RoundingMode.HALF_EVEN)''')
            if name == 'decimal-half-up':
                declaration = declaration.replace('HALF_EVEN', 'HALF_UP')
        setup = 'for (int i = 0; i < cents.length; i++) cents[i] = (i * 1664525 + 1013904223) >> 10;'
    if name.startswith('enum-'):
        declaration = 'enum Key {' + ','.join(f'ENTRY_{i:02}' for i in range(64)) + '}'
    if name == 'enum-array':
        declaration = declaration[:-1] + """;
            static int scan(int n, Key a, Key b, Key c) {
                Key[] values = new Key[n];
                for (int j = 0; j < n; j++) {
                    switch (j & 3) {
                        case 0: values[j] = a; break;
                        case 1: values[j] = b; break;
                        case 2: values[j] = c; break;
                    }
                }
                int hash = 1;
                for (int j = n - 1; j >= 0; j--) {
                    Key k = values[j];
                    hash = hash * 31 + (k == null ? -1 : k.ordinal());
                }
                return hash;
            }
        }"""
    with TemporaryDirectory() as tmp:
        base = Path(tmp)
        program = (source.replace('BODY', body).replace('COUNT', str(count))
                   .replace('SETUP', setup).replace('INPUT', arg)
                   .replace('DECLARATION', declaration))
        resources = []
        if name in ('encoding-id', 'encoding-alias', 'encoding-decode-name', 'properties-alias', 'properties-shared'):
            program = program.replace('String b) {', 'String b) throws Exception {')
            program = program.replace('String[] args) {', 'String[] args) throws Exception {')
        if name in ('properties-alias', 'properties-shared'):
            resources.append('settings.properties')
            (base / resources[0]).write_text('limit=3\nlabel=west\n' + ''.join(
                f'key{j}={j}\n' for j in range(30)) + 'limit=173\n')
        (base / 'Measure.java').write_text(program)
        release = '11' if name in ('lines-first', 'lines-count') else '8'
        run(['javac', '-Xlint:-options', '--release', release, 'Measure.java'], cwd=tmp, check=True)
        jar = base / 'app.jar'
        run(['jar', 'cfe', jar, 'Measure', *sorted(f.name for f in base.glob('*.class')), *resources], cwd=tmp, check=True)
        env, flags = None, []
        if name == 'environment-present':
            token = 'x' * 1024
            env = dict(os.environ, APP_TOKEN=token)
            flags = ['--allow-env', 'APP_TOKEN=' + token]
        reference = check_output([java, '-jar', jar], env=env, text=True).splitlines()[-1]
        modules = [base / f'{i}.wasm' for i in range(len(compilers))]
        times = [[] for _ in modules]
        for cli, module in zip(compilers, modules):
            run([cli, 'compile', '--java-version', version, jar, '-o', module], check=True)
        for order in (range(len(modules)), reversed(range(len(modules)))):
            for i in order:
                result = check_output([runtime, 'run', *flags, modules[i]], text=True).splitlines()
                if len(result) != 9 or result[-1] != reference:
                    raise SystemExit(f'{name} {compilers[i]} expected checksum {reference}, got {result}')
                times[i].extend(map(int, result[2:8]))
        for cli, module, samples in zip(compilers, modules, times):
            print(label, cli, module.stat().st_size, round(median(samples) / count, 2), reference,
                  sep='\t', flush=True)
PY
