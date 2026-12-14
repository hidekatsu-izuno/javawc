public class ScalarArrayProbe {
    static byte[] published;

    static int bytes(int n) {
        int acc = 0;
        for (int i = 0; i < n; ++i) {
            byte[] a = new byte[8192];
            acc += a[0];
            a[0] = (byte)(i * 31);
            acc ^= a[0] + a[1];
            a[0] = (byte)i;
            acc += a[0];
        }
        return acc;
    }

    static int small(int n, boolean flag) {
        char[] c = new char[2];
        short[] s = new short[2];
        boolean[] b = new boolean[2];
        int[] a = new int[3];
        c[1] = (char)n;
        s[0] = (short)n;
        b[0] = flag;
        a[2] = n + 31;
        int result = a[0] + a[2] + s[0] + c[1];
        return b[0] ? result : -result;
    }

    static long wide(long n, float x, double y) {
        long[] a = new long[7];
        float[] b = new float[5];
        double[] c = new double[8];
        a[3] = n;
        b[2] = x;
        c[7] = y;
        return a[3] ^ a[2] ^ Float.floatToRawIntBits(b[2]) ^ Double.doubleToRawLongBits(c[7]);
    }

    static int escape(int n) {
        byte[] a = new byte[3];
        a[1] = (byte)n;
        published = a;
        return a[1];
    }

    static int bad(int n) {
        int[] a = new int[4];
        a[1] = n;
        return a[1] + a[4];
    }

    static int computed(int n) {
        int[] a = new int[4];
        a[1] = 3;
        a[1 + n] = 42;
        return a[1];
    }

    static int dynamic(int n) {
        int[] a = new int[4];
        a[1] = n;
        a[n] = 42;
        return a[1];
    }

    public static void main(String[] args) {
        System.out.println(bytes(128));
        System.out.println(bytes(513));
        System.out.println(small(-1, true));
        System.out.println(small(32768, false));
        System.out.println(wide(Long.MIN_VALUE, -0.0f, 0.25));
        System.out.println(wide(7, Float.POSITIVE_INFINITY, -0.0));
        System.out.println(escape(-100));
        System.out.println(published[1]);
        System.out.println(computed(0));
        System.out.println(computed(1));
        System.out.println(dynamic(1));
        System.out.println(dynamic(3));
        try { bad(17); }
        catch (ArrayIndexOutOfBoundsException e) { System.out.println("bounds"); }
    }
}
