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

    static void bytes(byte[] a, byte[] b, int n) {
        for (int i = 0; i < n; i++) a[i] += b[i];
    }
    static void shorts(short[] a, short[] b, int n) {
        for (int i = 0; i < n; i++) a[i] *= b[i];
    }
    static void chars(char[] a, char[] b, int n) {
        for (int i = 0; i < n; i++) a[i] -= b[i];
    }
    static void bits(boolean[] a, boolean[] b, int n) {
        for (int i = 0; i < n; i++) a[i] ^= b[i];
    }

    static void copy(byte[] a, byte[] b, int n) {
        for (int i = 0; i < n; i++) a[i] = b[i];
    }

    static void copy(float[] a, float[] b, int n) {
        for (int i = 0; i < n; i++) a[i] = b[i];
    }

    static void checkCopy(byte[] a, byte[] b, int n) {
        try {
            copy(a, b, n);
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "@" + e.getStackTrace()[0].getLineNumber());
        }
        System.out.println(Arrays.toString(a));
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
        checkCopy(null, null, 0);
        checkCopy(null, null, -1);
        checkCopy(null, new byte[1], 1);
        checkCopy(new byte[1], null, 1);
        checkCopy(new byte[2], new byte[]{42}, 2);
        checkCopy(new byte[1], new byte[]{43, 44}, 2);
        byte[] dst = {1, 2, 3};
        checkCopy(dst, new byte[]{-128, 127, 0}, 2);
        checkCopy(dst, dst, 3);
        float[] floats = new float[2];
        copy(floats, new float[]{-0f, Float.intBitsToFloat(0x7fc01234)}, 2);
        for (float value : floats) System.out.println(Float.floatToRawIntBits(value));
        bytes(null, null, -1);
        byte[] x = {127, -128, 30};
        try { bytes(x, new byte[]{1, -1}, 3); }
        catch (ArrayIndexOutOfBoundsException e) { System.out.println("partial"); }
        System.out.println(Arrays.toString(x));
        bytes(x, x, 3);
        System.out.println(Arrays.toString(x));
        short[] y = {-32768, 32767, -1};
        shorts(y, new short[]{-1, 2, 32767}, 3);
        System.out.println(Arrays.toString(y));
        char[] c = {0, 1, 65535};
        chars(c, new char[]{1, 65535, 32768}, 3);
        for (char unit : c) System.out.println((int)unit);
        boolean[] bits = {true, true, false};
        bits(bits, new boolean[]{true, false, true}, 3);
        System.out.println(Arrays.toString(bits));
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
