import java.util.Arrays;

public class SortedMinimumProbe {
    static int min(int[] a) {
        int[] copy = a.clone();
        Arrays.sort(copy);
        return copy[0];
    }

    static long min(long[] a) { long[] t = a.clone(); Arrays.sort(t); return t[0]; }
    static byte min(byte[] a) { byte[] t = a.clone(); Arrays.sort(t); return t[0]; }
    static short min(short[] a) { short[] t = a.clone(); Arrays.sort(t); return t[0]; }
    static char min(char[] a) { char[] t = a.clone(); Arrays.sort(t); return t[0]; }

    static int[] escape;
    static int observed(int[] a) {
        int[] t = a.clone();
        escape = t;
        Arrays.sort(t);
        return t[0];
    }

    static void invalid(int[] a) {
        try {
            min(a);
            throw new AssertionError();
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + e.getStackTrace()[0].getLineNumber());
        }
    }

    public static void main(String[] args) {
        invalid(null);
        invalid(new int[0]);
        System.out.println(min(new long[]{Long.MAX_VALUE, Long.MIN_VALUE, 4}));
        System.out.println(min(new byte[]{0, 1, -128, 127}));
        System.out.println(min(new short[]{700, 901, -3456}));
        System.out.println((int) min(new char[]{65535, 32768, 2}));
        System.out.println(min(new int[]{Integer.MAX_VALUE, 0, Integer.MIN_VALUE}));
        int state = 123;
        long result = 0;
        for (int i = 0; i < 1025; i++) {
            int[] a = new int[1 + i % 31];
            for (int j = 0; j < a.length; j++) {
                state = state * 1664525 + 1013904223;
                a[j] = state;
            }
            int[] snapshot = a.clone();
            result = 31 * result + min(a);
            if (!Arrays.equals(snapshot, a)) throw new AssertionError();
        }
        System.out.println(result);
        System.out.println(observed(new int[]{4, 3, 3, 1}));
        System.out.println(Arrays.toString(escape));
    }
}
