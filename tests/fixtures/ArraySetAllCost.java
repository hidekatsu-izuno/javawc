import java.util.Arrays;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.function.IntUnaryOperator;

public class ArraySetAllCost {
    static void fill(int[] a, IntUnaryOperator f) {
        // BEGIN split
        int mid = a.length / 2;
        ForkJoinTask<?> tail = ForkJoinPool.commonPool().submit(() -> {
            for (int i = mid; i < a.length; i++) a[i] = f.applyAsInt(i);
        });
        for (int i = 0; i < mid; i++) a[i] = f.applyAsInt(i);
        tail.join();
        // END split
    }

    public static void main(String[] args) {
        int[] a = new int[65536];
        Thread caller = Thread.currentThread();
        fill(a, i -> Thread.currentThread() == caller ? 0 : 1);
        int others = 0;
        for (int v : a) others += v;
        System.out.println("worker elements " + others);
        long[] times = new long[9];
        for (int r = -3; r < times.length; r++) {
            int seed = r;
            IntUnaryOperator f = i -> i * 31 + seed;
            long t = System.nanoTime();
            fill(a, f);
            long elapsed = System.nanoTime() - t;
            if (r >= 0) times[r] = elapsed;
            for (int i = 0; i < a.length; i++)
                if (a[i] != i * 31 + seed) throw new AssertionError(i);
        }
        Arrays.sort(times);
        System.out.println("median ns " + times[times.length / 2]);
    }
}
