import java.util.Arrays;

public class AutoParallelProbe {
    static void add(int[] a, int[] b, int n) {
        for (int i = 0; i < n; ++i) a[i] += b[i];
    }

    static void subtract(int[] out, int[] a, int[] b, int n) {
        if (out == null || a == null || b == null) throw new NullPointerException();
        for (int i = 0; i < n; ++i) out[i] = a[i] - b[i];
    }

    static void multiply(int[] out, int[] b, int n) {
        for (int i = 0; i < n; ++i) out[i] *= b[i];
    }

    static void shifted(int[] a, int shift, int n) {
        if (a == null) throw new NullPointerException();
        for (int i = 0; i < n; ++i) a[i + shift] += a[i];
    }

    static void check(int[] a) {
        System.out.println(Arrays.hashCode(a));
    }

    private static int adjust(int x) {
        return (((x + 19) * -31) << 33) - 7;
    }

    static void transform(int[] out, int[] input, int n) {
        for (int i = 0; i < n; i++) out[i] = adjust(input[i]);
    }

    static void direct(int[] out, int[] input, int n) {
        for (int i = 0; i < n; i++) out[i] = (input[i] - 17) * 65537 + 3;
    }

    private static int affine(int value, int scale, int bias) {
        return value * scale + bias;
    }

    static void scaled(int[] out, int[] src, int scale, int bias, int n) {
        for (int i = 0; i < n; i++) out[i] = affine(src[i], scale, bias);
    }

    static void dynamic(int[] out, int[] src, int n, int offset, int scale, int shift) {
        for (int i = 0; i < n; i++) out[i] = ((src[i] - offset) * (scale + 3) << shift) + n;
    }

    static void indexed(int[] out, int[] src, int n, int scale) {
        for (int i = 0; i < n; i++) out[i] = affine(src[i], scale, i);
    }

    private static int calls;
    private static int stateful(int x) {
        return x + calls++;
    }

    static void update(int[] out, int[] input, int n) {
        for (int i = 0; i < n; i++) out[i] = stateful(input[i]);
    }

    static void maps(int[] a, int[] b, int n) {
        transform(a, b, n);
        check(a);
        direct(a, a, n);
        check(a);
        transform(null, null, 0);
        transform(a, b, 5);
        check(a);
        try {
            transform(a, b, n + 1);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            check(a);
        }
        try {
            direct(b, a, n + 1);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            check(b);
        }
        scaled(a, b, -37, Integer.MIN_VALUE, n);
        check(a);
        dynamic(a, a, n, Integer.MAX_VALUE, -9, 33);
        check(a);
        dynamic(a, b, n, 14, Integer.MAX_VALUE, -2);
        check(a);
        scaled(null, null, 3, 4, -1);
        try {
            scaled(a, b, 0, 77, n + 1);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            check(a);
        }
        indexed(a, b, n, -9);
        check(a);
        update(a, b, n);
        check(a);
        System.out.println(calls);
    }

    static int sum(int[] input) {
        int total = 0;
        for (int i = 0; i < input.length; i++) total += input[i];
        return total;
    }

    static int weighted(int[] input, int n, int scale, int bias, int seed) {
        int total = seed;
        for (int i = 0; i < n; i++) total += affine(input[i], scale, bias);
        return total;
    }

    static int enhanced(int[] input, int scale) {
        int total = -7;
        for (int value : input) total += (value - 13) * scale;
        return total;
    }

    static int dependent(int[] input, int n) {
        int total = 3;
        for (int i = 0; i < n; i++) total += input[i] * total;
        return total;
    }

    static int counted(int[] input, int n) {
        int total = 0;
        for (int i = 0; i < n; i++) total += stateful(input[i]);
        return total;
    }

    static int dot(int[] a, int[] b) {
        int total = 0;
        for (int i = 0; i < a.length; i++) total += a[i] * b[i];
        return total;
    }

    static int scaledDot(int[] a, int[] b, int n, int seed, int scale) {
        int total = seed;
        for (int i = 0; i < n; i++) total += a[i] * b[i] * scale + 13;
        return total;
    }

    static int reverseDot(int[] a, int[] b, int n) {
        int total = 0;
        for (int i = 0; i < n; i++) total += a[i] * b[n - i - 1];
        return total;
    }

    static void products(int[] a, int[] b, int n) {
        System.out.println(dot(a, a));
        System.out.println(scaledDot(a, b, n - 13, Integer.MIN_VALUE, -37));
        System.out.println(reverseDot(a, b, n));
        System.out.println(dot(new int[0], null));
        System.out.println(scaledDot(null, null, -1, 7, 3));
        try {
            dot(a, b);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("short rhs");
        }
        try {
            dot(a, null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null rhs");
        }
    }

    static void reductions(int[] a, int n) {
        System.out.println(sum(a));
        System.out.println(weighted(a, n - 19, -31, Integer.MAX_VALUE, Integer.MIN_VALUE));
        System.out.println(enhanced(a, -65537));
        System.out.println(dependent(a, n));
        System.out.println(counted(a, n));
        System.out.println(calls);
        System.out.println(weighted(null, 0, 1, 7, -5));
        System.out.println(sum(new int[0]));
        try {
            weighted(a, a.length + 1, 0, 3, 0);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("short");
        }
        try {
            System.out.println(enhanced(null, 3));
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        check(a);
    }

    private static int mix(int value) {
        return (value * 1664525 + 1013904223) ^ 0x537;
    }

    static int range(int n, int salt, int seed) {
        int total = seed;
        for (int i = 0; i < n; ++i) total += mix(i) ^ (i >>> salt);
        return total;
    }

    static int recurrence(int n, int salt) {
        int total = 0;
        for (int i = 0; i < n; ++i) total += (i ^ salt) * total + 1;
        return total;
    }

    static String checksum() {
        int[] a = new int[(1 << 20) + 7];
        int[] b = new int[a.length];
        Arrays.fill(a, 0x7fffffff);
        Arrays.fill(b, 3);
        add(a, b, a.length);
        transform(a, a, a.length);
        scaled(a, a, -17, 31, a.length);
        return Integer.toString(Arrays.hashCode(a) ^ dot(a, b) ^ weighted(a, a.length, 11, -17, 13) ^ range(a.length, 5, -19));
    }

    static void product(double[] a, double[] b, double[] c, int n) {
        for (int i = 0; i < n; i++)
            for (int k = 0; k < n; k++)
                for (int j = 0; j < n; j++)
                    c[i*n+j] += a[i*n+k] * b[k*n+j];
    }

    static void cached(double[] a, double[] b, double[] c, int n) {
        for (int i = 0; i < n; i++) {
            int row = i*n;
            for (int k = 0; k < n; k++) {
                double x = a[row+k];
                int base = k*n;
                for (int j = 0; j < n; j++)
                    c[row+j] += x * b[base+j];
            }
        }
    }

    static void matrices() {
        int n = 161;
        double[] a = new double[n*n];
        double[] b = new double[n*n];
        double[] c = new double[n*n+1];
        for (int i = 0; i < a.length; i++) {
            a[i] = (i % 97 - 51) / 317.0;
            b[i] = (i % 71 - 32) / 257.0;
        }
        Arrays.fill(c, 0.1);
        product(a, b, c, n);
        System.out.println(Arrays.hashCode(c));
        cached(a, a, c, n);
        System.out.println(Arrays.hashCode(c));
        product(a, b, a, n);
        System.out.println(Arrays.hashCode(a));
        cached(a, b, b, n);
        System.out.println(Arrays.hashCode(b));
        product(a, b, c, 3);
        product(null, null, null, 0);
        try {
            product(a, b, c, n+1);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println(Arrays.hashCode(c));
        }
    }

    public static void main(String[] args) {
        System.out.println(checksum());
        System.out.println(range(-1, -3, 71));
        System.out.println(range(19, 33, 7));
        System.out.println(range((1 << 20) + 7, -33, Integer.MAX_VALUE));
        System.out.println(recurrence((1 << 20) + 7, 31));
        matrices();
        int n = (1 << 20) + 7;
        int[] a = new int[n + 2];
        int[] b = new int[n];
        int[] out = new int[n];
        for (int i = 0; i < n; ++i) {
            a[i] = i * 1664525 + 1013904223;
            b[i] = (i + 37) * 65537;
        }
        products(a, b, n);
        add(a, b, 23);
        add(a, b, n);
        check(a);
        subtract(out, a, b, n);
        check(out);
        multiply(out, out, n);
        check(out);
        shifted(a, 1, n);
        check(a);
        try {
            add(a, b, n + 1);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {
            check(a);
        }
        Arrays.sort(a, 1, n + 1);
        check(a);
        // Repeated non-monotonic inputs let the scheduler compare with
        // serial sorting without replaying any Java side effects.
        for (int pass = 0; pass < 6; pass++) {
            for (int i = 0; i < n; i++) a[i+1] = (i * 31 + pass) & 127;
            Arrays.sort(a, 1, n+1);
            check(a);
        }
        Arrays.parallelSort(out);
        check(out);
        maps(a, b, n);
        reductions(a, n);
    }
}
