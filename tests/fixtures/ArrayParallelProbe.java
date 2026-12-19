import java.util.Arrays;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.TimeUnit;

public class ArrayParallelProbe {
    static boolean reference;
    static final Thread caller = Thread.currentThread();
    static boolean otherThread;
    static int first, calls;

    static synchronized void record(int index) {
        if (calls++ == 0) first = index;
        if (Thread.currentThread() != caller) otherThread = true;
    }

    static void report(String name) {
        System.out.println("trace " + name + " calls=" + calls + " first=" + first
                + " otherThread=" + otherThread);
        calls = 0;
        otherThread = false;
    }

    static void settle() {
        if (!ForkJoinPool.commonPool().awaitQuiescence(10, TimeUnit.SECONDS))
            throw new AssertionError("unfinished array task");
    }

    static int changed(int[] a) {
        int n = 0;
        for (int x : a) if (x != 0) n++;
        return n;
    }

    static void sort(int n, boolean fail) {
        Integer[] values = new Integer[n + 2];
        for (int i = 0; i < values.length; i++) values[i] = i;
        try {
            Arrays.parallelSort(values, 1, n + 1, (a, b) -> {
                record(a);
                if (fail && (a == n / 3 || b == n / 3)) throw new IllegalStateException();
                return Integer.compare(a % 37, b % 37);
            });
            if (fail) throw new AssertionError("comparator did not fail");
            // Equal keys must retain the original order across partition boundaries.
            int index = 1, mismatches = 0, reversals = 0;
            boolean[] seen = new boolean[n+1];
            for (int i = 1; i <= n; i++) {
                int v = values[i];
                if (v < 1 || v > n || seen[v]) throw new AssertionError("permutation");
                seen[v] = true;
                if (i == 1) continue;
                int prev = values[i-1];
                if (prev % 37 > v % 37) throw new AssertionError("key order");
                if (prev % 37 == v % 37 && prev > v) reversals++;
            }
            for (int key = 0; key < 37; key++)
                for (int i = key == 0 ? 37 : key; i <= n; i += 37)
                    if (values[index++] != i) mismatches++;
            System.out.println("trace sort unstable positions " + mismatches + " reversals=" + reversals);
            if (mismatches != 0) {
                if (!reference) throw new AssertionError("unstable sort");
                // Preserve the observed discrepancy above. Supply the stable
                // result as the oracle even on JDKs with an unstable merge.
                for (int i = 1; i <= n; i++) values[i] = i;
                Arrays.sort(values, 1, n + 1, (a, b) -> Integer.compare(a % 37, b % 37));
            }
            System.out.println("result stable " + Arrays.hashCode(values));
        } catch (IllegalStateException ex) {
            if (!fail) throw ex;
            settle();
            int changes = 0;
            for (int i = 1; i <= n; i++) if (!Integer.valueOf(i).equals(values[i])) changes++;
            System.out.println("trace sort after failure " + changes);
        }
        if (values[0] != 0 || values[n+1] != n+1) throw new AssertionError("sort range");
        report(fail ? "sort failure" : "sort");
    }

    static void exceptional(int n) {
        int[] generated = new int[n];
        try {
            Arrays.parallelSetAll(generated, i -> {
                if (i == n / 3) throw new IllegalStateException();
                return i + 1;
            });
            throw new AssertionError("generator did not fail");
        } catch (IllegalStateException expected) {
            settle();
            for (int i = 0; i < n; i++)
                if (generated[i] != 0 && (generated[i] != i + 1 || i == n / 3))
                    throw new AssertionError("unexpected store");
            System.out.println("trace setAll after failure " + changed(generated));
        }
        int[] sums = new int[n + 2];
        Arrays.fill(sums, 1, n + 1, 1);
        sums[n / 3] = -1;
        try {
            Arrays.parallelPrefix(sums, 1, n + 1, (a, b) -> {
                if (a < 0 || b < 0) throw new IllegalStateException();
                return a + b;
            });
            throw new AssertionError("prefix did not fail");
        } catch (IllegalStateException expected) {
            settle();
            if (sums[0] != 0 || sums[n+1] != 0) throw new AssertionError("range");
            int count = 0;
            for (int i = 1; i <= n; i++) if (sums[i] > 1) count++;
            System.out.println("trace prefix after failure " + count);
        }
    }

    static void rounding(int n) {
        double[] a = new double[n + 2];
        double[] values = {0x1p54, 1, -0x1p54, 1};
        for (int i = 1; i <= n; i++) a[i] = values[(i - 1) % 4];
        Arrays.parallelPrefix(a, 1, n + 1, Double::sum);
        double sum = 0;
        int differences = 0;
        for (int i = 1; i <= n; i++) {
            sum += values[(i - 1) % 4];
            if (a[i] != sum) differences++;
        }
        if (a[0] != 0 || a[n+1] != 0) throw new AssertionError("range");
        System.out.println("trace prefix " + n + " rounded=" + differences);
    }

    public static void main(String[] args) {
        reference = args.length > 0 && args[0].equals("reference");
        int n = 16385;
        if (args.length > 1 && args[1].equals("sortFailure")) {
            System.out.println("starting comparator failure");
            sort(n, true);
            return;
        }
        int[] a = new int[n];
        Arrays.parallelSetAll(a, i -> { record(i); return n - i; });
        if (calls != n) throw new AssertionError("calls");
        for (int i = 0; i < n; i++) if (a[i] != n - i) throw new AssertionError(i);
        report("setAll");
        Arrays.parallelSort(a, 1, n - 1);
        if (a[0] != n || a[n - 1] != 1) throw new AssertionError("sort range");
        for (int i = 1; i < n-1; i++) if (a[i] != i + 1) throw new AssertionError(i);
        Arrays.parallelPrefix(a, 1, n - 1, (x, y) -> { record(y); return x + y; });
        int total = 0;
        for (int i = 1; i < n-1; i++) {
            total += i + 1;
            if (a[i] != total) throw new AssertionError(i);
        }
        report("prefix");
        System.out.println("result " + Arrays.hashCode(a));
        for (int size : new int[]{16, 17, 63, 64, 65, 8192, 8193, n}) rounding(size);
        sort(n, false);
        exceptional(n);
        System.out.println("result exceptions");
    }
}
