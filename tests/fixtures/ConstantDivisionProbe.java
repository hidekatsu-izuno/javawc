public class ConstantDivisionProbe {
    static int calls;
    static int next(int x) {
        calls++;
        if (x == 42) throw new IllegalArgumentException();
        return x;
    }
    static int zero(int x) { return next(x) / 0; }
    static int positive(int x, int n) {
        if (n <= 0) return -42;
        return (x / n) ^ (x % n);
    }
    static int nonzero(int x, int n) {
        if (n == 0) return 0;
        return (x / n) ^ (x % n);
    }
    static long positiveLong(long x, long n) {
        if (n > 0L) return x / n + x % n;
        if (n != 0L) return x % n;
        return 123L;
    }
    static int change(int x, int n, boolean replace) {
        if (n <= 0) return 0;
        if (replace) n = -1;
        return x / n;
    }
    static int increment(int x, int n) {
        if (n <= 0) return 0;
        n--;
        return x / n;
    }
    static int merged(int x, int n, boolean left) {
        if (left) {
            if (n <= 0) return 1;
        } else if (n == 0) return 2;
        return x / n + x % n;
    }
    static long mix(int x, long y) {
        long h = x / -1;
        h = h * 31 + x % -1;
        h = h * 31 + x / 1;
        h = h * 31 + next(x) % 1;
        h = h * 31 + x / 13;
        h = h * 31 + x % -13;
        h = h * 31 + x / Integer.MIN_VALUE;
        h = h * 31 + y / -1L;
        h = h * 31 + y % -1L;
        h = h * 31 + y / 1L;
        h = h * 31 + y % 1L;
        h = h * 31 + y / -13L;
        h = h * 31 + y % 13L;
        h = h * 31 + y / Long.MIN_VALUE;
        return h;
    }
    public static void main(String[] args) {
        for (int x : new int[]{Integer.MIN_VALUE, -13, -1, 0, 1, 13, Integer.MAX_VALUE}) {
            System.out.println(positive(Integer.MIN_VALUE, x));
            System.out.println(positiveLong(Long.MIN_VALUE, x));
            System.out.println(nonzero(Integer.MIN_VALUE, x));
            System.out.println(change(Integer.MIN_VALUE, x, true));
            System.out.println(merged(Integer.MIN_VALUE, x, false));
            System.out.println(merged(Integer.MIN_VALUE, x, true));
            try { System.out.println(increment(17, x)); }
            catch (ArithmeticException e) { System.out.println("decrement"); }
            System.out.println(mix(x, x));
            System.out.println(mix(x, ((long)x) << 32));
        }
        System.out.println(mix(0, Long.MAX_VALUE));
        for (int x : new int[]{0, 42}) {
            try { System.out.println(zero(x)); }
            catch (ArithmeticException e) { System.out.println(e.getMessage()); }
            catch (IllegalArgumentException e) { System.out.println("argument"); }
        }
        try { System.out.println(next(42) % -1); }
        catch (IllegalArgumentException e) { System.out.println("remainder"); }
        try { System.out.println((long)next(1) % 0L); }
        catch (ArithmeticException e) { System.out.println(e.getMessage()); }
        System.out.println(calls);
    }
}
