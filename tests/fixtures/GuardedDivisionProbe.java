public class GuardedDivisionProbe {
    static int effects;
    static int input() {
        effects = effects * 10 + 1;
        return Integer.MIN_VALUE;
    }
    static final class MathOps {
        static { effects = effects * 10 + 2; }
        static int div(int x, int y) { return x / y; }
        static int rem(int x, int y) { return x % y; }
        static long quotient(long x, long y) { return x / y; }
        static long modulus(long x, long y) { return x % y; }
        static int combined(int x, int n) { return (x / n) * 31 + x % n; }
        static long combined(long x, long n) { return x % n - (x / n) * 17L; }
        static int repeated(int x, int n) { return (x % n) ^ ((x % n) + x - n); }
        static long repeated(long x, long n) { return x / n + (x / n) * n; }
        static int adjusted(int x, int n) { return x / n + x % (n - 1); }
        static int reversed(int x, int n) { return x / n + n % x; }
        static int observed(int x, int n) { effects++; return x / n + x % n; }
        static int reverse(int x, int y) { return y / x; }
        static int sideEffect(int x, int y) { effects++; return x / y; }
    }

    static int first(int d) {
        if (d < 1) return 0;
        return MathOps.div(input(), d);
    }
    static int intCase(int d) {
        int x = Integer.MIN_VALUE;
        int result = d;
        if (d != -1 && d != 0) result ^= MathOps.div(x, d);
        if (d != 0) result += MathOps.rem(x, d);
        if (d <= -2) result += MathOps.div(x, d);
        if (1 <= d) result ^= MathOps.sideEffect(x, d);
        if (d < 0) result += MathOps.div(x, d);
        if (d >= 1) result ^= MathOps.reverse(x, d);
        return result;
    }
    static long longCase(long d) {
        long x = Long.MIN_VALUE;
        long result = d;
        if (d != 0L && -1L != d) result += MathOps.quotient(x, d);
        if (-1L > d) result ^= MathOps.quotient(x, d);
        if (d < 0L) result ^= MathOps.modulus(x, d);
        if (2L <= d) result += MathOps.quotient(x, d);
        if (d <= -1L) result += MathOps.quotient(x, d);
        return result;
    }
    static int invalidated(int d, boolean change) {
        if (d == -1 || d == 0) return -1;
        if (change) d = 0;
        return MathOps.div(123, d);
    }
    static int joined(int d, boolean left) {
        if (left) {
            if (d == 0) return 17;
        } else if (d == -1) return 23;
        return MathOps.div(Integer.MIN_VALUE, d);
    }
    static int combined(int x, int n) {
        if (n == 0 || n == -1) return 1;
        return MathOps.combined(x, n) ^ MathOps.observed(x, n);
    }
    static long combined(long x, long n) {
        if (n == 0L || n == -1L) return 2L;
        return MathOps.combined(x, n) + MathOps.repeated(x, n);
    }
    static int repeated(int x, int n) {
        if (n == 0) return 3;
        return MathOps.repeated(x, n);
    }
    static int unsafe(int x, int n, boolean reversed) {
        if (n < 1) return 4;
        return reversed ? MathOps.reversed(x, n) : MathOps.adjusted(x, n);
    }
    public static void main(String[] args) {
        System.out.println(first(0));
        System.out.println(effects);
        System.out.println(first(2));
        System.out.println(effects);
        for (int d : new int[]{Integer.MIN_VALUE, -42, -2, -1, 0, 1, 2, 13, Integer.MAX_VALUE}) {
            System.out.println(intCase(d));
            System.out.println(longCase(d));
            for (boolean b : new boolean[]{true, false}) {
                try { System.out.println(invalidated(d, b)); }
                catch (ArithmeticException e) { System.out.println("changed"); }
                try { System.out.println(joined(d, b)); }
                catch (ArithmeticException e) { System.out.println("joined"); }
            }
        }
        int[] values = {Integer.MIN_VALUE, -37, -2, -1, 0, 1, 2, 47, Integer.MAX_VALUE};
        for (int x : values) {
            for (int n : values) {
                System.out.println(combined(x, n));
                System.out.println(repeated(x, n));
                try { System.out.println(unsafe(x, n, false)); }
                catch (ArithmeticException e) { System.out.println("adjusted"); }
                try { System.out.println(unsafe(x, n, true)); }
                catch (ArithmeticException e) { System.out.println("reversed"); }
                try { System.out.println(MathOps.combined(x, n)); }
                catch (ArithmeticException e) { System.out.println("unguarded"); }
            }
        }
        long[] wide = {Long.MIN_VALUE, -900000000001L, -2, -1, 0, 1, 2, 900000000001L, Long.MAX_VALUE};
        for (long x : wide) {
            for (long n : wide) System.out.println(combined(x, n));
        }
        System.out.println(longCase(Long.MIN_VALUE));
        System.out.println(longCase(Long.MAX_VALUE));
        System.out.println(effects);
    }
}
