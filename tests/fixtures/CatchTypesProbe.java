public class CatchTypesProbe {
    static int finished;

    static int divide(int n) { return 100 / n; }

    static int exact(int n) {
        try { return divide(n); }
        catch (NullPointerException ex) { return -1; }
        catch (ArithmeticException ex) {
            System.out.println(ex.getMessage());
            return -2;
        }
        catch (RuntimeException ex) { return -3; }
        finally { finished++; }
    }

    static long parent(long n) {
        try { return Long.MIN_VALUE % n; }
        catch (IllegalArgumentException ex) { return -4; }
        catch (RuntimeException ex) { return -5; }
    }

    static int propagate(int n) {
        try { return 100 / n; }
        catch (NullPointerException ex) { return -6; }
    }

    static int mixed(int n, int[] a) {
        try { return 100 / n + a[0]; }
        catch (NullPointerException ex) { return -7; }
        catch (ArithmeticException ex) { return -8; }
        catch (IndexOutOfBoundsException ex) { return -9; }
    }

    public static void main(String[] args) {
        System.out.println(exact(0));
        System.out.println(exact(4));
        System.out.println(finished);
        System.out.println(parent(0));
        System.out.println(parent(-1));
        try { System.out.println(propagate(0)); }
        catch (ArithmeticException ex) { System.out.println(ex.getMessage()); }
        System.out.println(mixed(0, null));
        System.out.println(mixed(1, null));
        System.out.println(mixed(1, new int[0]));
    }
}
