import java.util.Arrays;

public class ArrayLoopProbe {
    static void add(int[] a, int[] b, int n) {
        for (int i = 0; i < n; i++) a[i] += b[i];
    }

    static void xor(long[] a, long[] b, int n) {
        for (int i = 0; i < n; i++) a[i] ^= b[i];
    }

    static void multiply(float[] a, float[] b, int n) {
        for (int i = 0; i < n; i++) a[i] *= b[i];
    }

    static void divide(double[] a, double[] b, int n) {
        for (int i = 0; i < n; i++) a[i] /= b[i];
    }

    static void check(int[] a, int[] b, int n) {
        try {
            add(a, b, n);
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "@" + e.getStackTrace()[0].getLineNumber());
        }
        System.out.println(Arrays.toString(a));
    }

    public static void main(String[] args) {
        check(null, null, 0);
        check(null, null, Integer.MIN_VALUE);
        check(null, new int[1], 1);
        check(new int[2], null, 1);
        check(new int[1], new int[]{7, 8}, 2);
        check(new int[2], new int[]{11}, 2);
        check(new int[2], new int[]{3, 5}, Integer.MAX_VALUE);
        check(new int[]{1, 2}, new int[]{7, 8}, 1);
        int[] a = {1, Integer.MAX_VALUE};
        check(a, a, 2);
        long[] l = {1, 2};
        xor(l, new long[]{Long.MIN_VALUE, 5}, 2);
        System.out.println(Arrays.toString(l));
        float[] f = {-1.0f, 4.0f};
        multiply(f, new float[]{0.0f, 3.0f}, 2);
        System.out.println(Arrays.toString(f));
        double[] d = {1.0, 0.0, 3.0};
        divide(d, new double[]{0.0, 0.0, 2.0}, 3);
        System.out.println(Arrays.toString(d));
    }
}
