import java.util.Arrays;

public class StagedLoopProbe {
    // Each iteration must observe the write immediately preceding it.
    static void shifted(int[] values, int shift, int count) {
        if (values == null) throw new NullPointerException();
        for (int n = 0; n < 2; n++) {
            for (int i = 0; i < count; i++) {
                values[shift + i] += values[i];
            }
        }
    }

    static void interrupted(int[] values, int divisor, int delta) {
        if (values == null) throw new NullPointerException();
        for (int n = 0; n < 2; n++) {
            for (int i = 0; i < values.length; i++) {
                values[i] += delta;
            }
            values[0] = 10 / (divisor - n);
        }
    }

    static void mixed(int[] values, int[] other, int delta) {
        if (values == null) throw new NullPointerException();
        for (int n = 0; n < 2; n++) {
            for (int i = 0; i < values.length; i++) {
                values[i] += delta;
            }
            values[0] += other[1];
        }
    }

    public static void main(String[] args) {
        int[] a = new int[513];
        Arrays.fill(a, 1);
        shifted(a, 1, 512);
        System.out.println(a[1] + " " + a[256] + " " + a[512]);
        shifted(a, 0, 512);
        System.out.println(a[1] + " " + a[256] + " " + a[512]);
        try {
            interrupted(a, 1, 3);
        } catch (ArithmeticException expected) {
            System.out.println(a[0] + " " + a[512]);
        }
        mixed(a, a, 2);
        System.out.println(a[0] + " " + a[1]);
        String s = "abc";
        System.out.println(s.indexOf("abcd") + " " + s.lastIndexOf("abcd"));
    }
}
