import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class CliBench {
    private static final Pattern LOG_PATTERN = Pattern.compile(
            "^(\\d{4}-\\d{2}-\\d{2})T(\\d{2}:\\d{2}:\\d{2})\\s+(\\w+)\\s+req=(\\d+)\\s+ms=(\\d+)\\s+path=([/a-z0-9_-]+)$");

    private static final class Node {
        final Node left;
        final Node right;
        final int value;

        Node(Node left, Node right, int value) {
            this.left = left;
            this.right = right;
            this.value = value;
        }
    }

    private static long benchSieve() {
        final int limit = 1_000_000;
        boolean[] composite = new boolean[limit + 1];
        for (int i = 2; i * i <= limit; i++) {
            if (!composite[i]) {
                for (int j = i * i; j <= limit; j += i) {
                    composite[j] = true;
                }
            }
        }
        long count = 0;
        long sum = 0;
        for (int i = 2; i <= limit; i++) {
            if (!composite[i]) {
                count++;
                sum += i;
            }
        }
        return (count << 32) ^ sum;
    }

    private static long benchMatmul() {
        final int n = 160;
        double[] a = new double[n * n];
        double[] b = new double[n * n];
        double[] c = new double[n * n];
        for (int i = 0; i < n; i++) {
            for (int j = 0; j < n; j++) {
                a[i * n + j] = ((i * 13 + j * 7) % 97) * 0.01;
                b[i * n + j] = ((i * 5 + j * 11) % 89) * 0.01;
            }
        }
        for (int i = 0; i < n; i++) {
            int iRow = i * n;
            for (int k = 0; k < n; k++) {
                double aik = a[iRow + k];
                int kRow = k * n;
                for (int j = 0; j < n; j++) {
                    c[iRow + j] += aik * b[kRow + j];
                }
            }
        }
        double sum = 0.0;
        for (int i = 0; i < c.length; i++) {
            sum += c[i];
        }
        return Math.round(sum * 1000.0);
    }

    private static Node buildTree(int depth, int seed) {
        if (depth == 0) {
            return new Node(null, null, seed);
        }
        return new Node(
                buildTree(depth - 1, seed * 2 + 1),
                buildTree(depth - 1, seed * 2 + 2),
                seed);
    }

    private static int checkTree(Node node) {
        if (node.left == null) {
            return node.value;
        }
        return node.value + checkTree(node.left) - checkTree(node.right);
    }

    private static long benchGcTree() {
        Node longLived = buildTree(14, 1);
        long total = 0;
        for (int i = 0; i < 32; i++) {
            Node temp = buildTree(13, i);
            total += checkTree(temp);
        }
        total += checkTree(longLived);
        return total;
    }

    private static long benchCollections() {
        final int count = 30_000;
        Map<String, Integer> map = new HashMap<>(count * 2);
        List<String> keys = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            int v = (i * 1103515245 + 12345) & 0x7fffffff;
            String key = "item-" + (v % 100000) + "-" + i;
            map.put(key, v);
            keys.add(key);
        }
        keys.sort(Comparator.naturalOrder());
        long sum = 0;
        for (int i = 0; i < count; i++) {
            Integer val = map.get(keys.get(i));
            if (val != null) {
                sum += (val & 0xffffL) * (i + 1);
            }
        }
        return sum;
    }

    private static long benchStringRegex() {
        final int lines = 5_000;
        String[] levels = {"INFO", "WARN", "ERROR", "DEBUG"};
        String[] paths = {"/api/v1/items", "/api/v1/users", "/health", "/orders/checkout"};
        long totalMs = 0;
        long matched = 0;
        StringBuilder sb = new StringBuilder(96);
        for (int i = 0; i < lines; i++) {
            sb.setLength(0);
            sb.append("2026-12-24T07:")
              .append(i % 60 < 10 ? "0" : "").append(i % 60).append(':')
              .append((i * 7) % 60 < 10 ? "0" : "").append((i * 7) % 60)
              .append(' ').append(levels[i & 3])
              .append(" req=").append(100000 + i)
              .append(" ms=").append((i * 37) % 500)
              .append(" path=").append(paths[i & 3]);
            Matcher m = LOG_PATTERN.matcher(sb.toString());
            if (m.matches()) {
                matched++;
                totalMs += Integer.parseInt(m.group(5)) + m.group(6).length();
            }
        }
        return (matched << 32) ^ totalMs;
    }

    private static long benchSha256() {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[65536];
            for (int i = 0; i < buf.length; i++) {
                buf[i] = (byte) ((i * 31 + 17) & 0xff);
            }
            for (int r = 0; r < 256; r++) {
                buf[0] = (byte) r;
                md.update(buf);
            }
            byte[] digest = md.digest();
            long h = 0;
            for (int i = 0; i < 8; i++) {
                h = (h << 8) | (digest[i] & 0xffL);
            }
            return h;
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    private interface Bench {
        long run();
    }

    private static void runSuite(String name, Bench bench, int warmup, int iters) {
        long expected = 0;
        for (int i = 1; i <= warmup + iters; i++) {
            long t0 = System.nanoTime();
            long res = bench.run();
            long t1 = System.nanoTime();
            if (i == 1) {
                expected = res;
            } else if (res != expected) {
                throw new IllegalStateException("Checksum mismatch in " + name + ": " + res + " != " + expected);
            }
            String phase = i <= warmup ? "warmup" : "measure";
            double ms = (t1 - t0) / 1_000_000.0;
            System.out.printf("RESULT\t%s\t%s\t%d\t%.3f\t%d%n", name, phase, i, ms, res);
        }
    }

    public static void main(String[] args) {
        int warmup = 5;
        int iters = 10;
        String filter = "all";
        for (int i = 0; i < args.length; i++) {
            if ("--warmup".equals(args[i]) && i + 1 < args.length) {
                warmup = Integer.parseInt(args[++i]);
            } else if ("--iters".equals(args[i]) && i + 1 < args.length) {
                iters = Integer.parseInt(args[++i]);
            } else if ("--bench".equals(args[i]) && i + 1 < args.length) {
                filter = args[++i];
            }
        }
        String[] names = {"sieve", "matmul", "gc_tree", "collections", "string_regex", "sha256"};
        Bench[] benches = {
                CliBench::benchSieve,
                CliBench::benchMatmul,
                CliBench::benchGcTree,
                CliBench::benchCollections,
                CliBench::benchStringRegex,
                CliBench::benchSha256
        };
        for (int i = 0; i < names.length; i++) {
            if ("all".equals(filter) || filter.equals(names[i])) {
                runSuite(names[i], benches[i], warmup, iters);
            }
        }
    }
}
