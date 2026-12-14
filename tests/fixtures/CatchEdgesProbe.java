public class CatchEdgesProbe {
    static int finished;

    static int leaf(int x) { return x * 31 + 7; }
    static int outer(int x) { return leaf(x) ^ 37; }

    static int pure(int x) {
        try { return outer(x); }
        catch (RuntimeException ex) { return -1; }
    }

    static int branch(int x) {
        try {
            if (x < 0) return leaf(-x);
            return leaf(x);
        } catch (RuntimeException ex) {
            return -2;
        } finally {
            finished++;
        }
    }

    static int divide(int n) { return 100 / n; }
    static int guarded(int n) {
        try {
            return divide(n);
        } catch (ArithmeticException ex) {
            System.out.println(ex.getStackTrace()[0].getMethodName());
            return -3;
        } finally {
            finished++;
        }
    }

    static final class Broken {
        static int value = divide(0);
        static int read(int i) { return i; }
    }

    static int initialization() {
        try { return Broken.read(1); }
        catch (ExceptionInInitializerError ex) { return -4; }
        catch (NoClassDefFoundError ex) { return -5; }
    }

    static int implicit(int[] a) {
        try { return a[0]; }
        catch (NullPointerException ex) { return -6; }
        catch (IndexOutOfBoundsException ex) { return -7; }
    }

    static int nested(int x) {
        try {
            try { return divide(x); }
            catch (ArithmeticException ex) { throw ex; }
            finally { finished++; }
        } catch (ArithmeticException ex) {
            return -8;
        }
    }

    static int callback(Runnable r) {
        try { r.run(); return 0; }
        catch (IllegalStateException ex) { return -9; }
    }

    public static void main(String[] args) {
        System.out.println(pure(47));
        System.out.println(branch(-13));
        System.out.println(branch(17));
        System.out.println(guarded(2));
        System.out.println(guarded(0));
        System.out.println(initialization());
        System.out.println(initialization());
        System.out.println(implicit(null));
        System.out.println(implicit(new int[0]));
        System.out.println(nested(0));
        System.out.println(nested(5));
        System.out.println(callback(() -> { throw new IllegalStateException(); }));
        System.out.println(finished);
    }
}
