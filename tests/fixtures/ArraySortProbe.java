import java.util.Arrays;
import java.util.Comparator;

public class ArraySortProbe {
    static void largeRange(int n) {
        int size = n + 2;
        short[] s = new short[size];
        char[] c = new char[size];
        int[] a = new int[size];
        long[] l = new long[size];
        float[] f = new float[size];
        double[] d = new double[size];
        int seed = 19;
        for (int i = 0; i < size; ++i) {
            seed = seed * 1664525 + 1013904223;
            s[i] = (short) seed;
            c[i] = (char) seed;
            a[i] = seed;
            l[i] = ((long)seed << 32) | i;
            f[i] = i % 3 == 0 ? -0.0f : i % 5 == 0 ? 0.0f : seed;
            d[i] = i % 7 == 0 ? -0.0d : i % 11 == 0 ? 0.0d : seed;
        }
        f[1] = Float.NaN;
        d[2] = Double.NaN;
        Arrays.parallelSort(s, 1, n + 1);
        Arrays.parallelSort(c, 1, n + 1);
        Arrays.parallelSort(a, 1, n + 1);
        Arrays.parallelSort(l, 1, n + 1);
        Arrays.parallelSort(f, 1, n + 1);
        Arrays.parallelSort(d, 1, n + 1);
        for (int i = 2; i <= n; i++) {
            if (s[i-1] > s[i] || c[i-1] > c[i] || a[i-1] > a[i] || l[i-1] > l[i]
                    || Float.compare(f[i-1], f[i]) > 0 || Double.compare(d[i-1], d[i]) > 0)
                throw new AssertionError(i);
        }
        System.out.println(n + " " + Arrays.hashCode(s) + " " + Arrays.hashCode(c)
            + " " + Arrays.hashCode(a) + " " + Arrays.hashCode(l)
            + " " + Arrays.hashCode(f) + " " + Arrays.hashCode(d));
    }

    static void range(int n, int mode) {
        byte[] data = new byte[n + 7];
        data[0] = 127;
        data[n + 6] = -128;
        int seed = 17;
        for (int i = 0; i < n; i++) {
            seed = seed * 1664525 + 1013904223;
            int rank = i * 256 / n;
            data[i + 3] = (byte)(mode == 0 ? seed >>> 24 :
                mode == 1 ? rank - 128 : mode == 2 ? 127 - rank : -1);
        }
        byte[] copy = data.clone();
        Arrays.sort(data, 3, n + 3);
        Arrays.parallelSort(copy, 3, n + 3);
        if (!Arrays.equals(copy, data)) throw new AssertionError();
        if (data[0] != 127 || data[n + 6] != -128) throw new AssertionError();
        for (int i = 4; i < n + 3; i++) {
            if (data[i] < data[i - 1]) throw new AssertionError();
        }
        System.out.println(Arrays.hashCode(data));
    }

    static void error(byte[] a, int from, int to) {
        try {
            Arrays.parallelSort(a, from, to);
            throw new AssertionError();
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    public static void main(String[] args) {
        for (int n : new int[]{262143, 262144, 262145}) largeRange(n);
        for (int n : new int[]{0, 1, 2, 16, 127, 128, 129, 256, 4095, 4096, 4097, 65536, 65537})
            for (int mode = 0; mode < 4; mode++) range(n, mode);

        byte[] bytes = {4, -128, 127, 0, -3};
        Arrays.parallelSort(bytes);
        System.out.println(Arrays.toString(bytes));
        error(bytes, -1, -2);
        error(bytes, -1, 9);
        error(bytes, 3, 6);
        error(null, 3, 1);
        short[] s = {5, -1, 32767, -32768, 0, 1};
        char[] c = {5, 65535, 32767, 32768, 0, 1};
        Arrays.parallelSort(s, 1, 5);
        Arrays.parallelSort(c, 1, 5);
        System.out.println(Arrays.toString(s));
        System.out.println(Arrays.hashCode(c));
        int[] i = {6, -9, 2};
        long[] l = {-3, 4, 2, 0};
        float[] f = {Float.NaN, 0f, -0f};
        double[] d = {0d, Double.NaN, -0d};
        Arrays.parallelSort(i);
        Arrays.parallelSort(l, 1, 4);
        Arrays.parallelSort(f);
        Arrays.parallelSort(d);
        System.out.println(Arrays.toString(i) + Arrays.toString(l));
        System.out.println(Arrays.toString(f) + Arrays.toString(d));
        String[] names = {"x", "bb", "aa", "d", "c"};
        Comparator<String> length = (a, b) -> a.length() - b.length();
        Arrays.parallelSort(names, 1, 5, length);
        System.out.println(Arrays.toString(names));
        Arrays.parallelSort(names, 1, 4);
        System.out.println(Arrays.toString(names));
        Arrays.parallelSort(names, length);
        System.out.println(Arrays.toString(names));
        Arrays.parallelSort(names);
        System.out.println(Arrays.toString(names));
    }
}
