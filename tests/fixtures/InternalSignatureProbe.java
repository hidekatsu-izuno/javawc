import java.lang.reflect.Method;
import java.util.function.IntBinaryOperator;

public class InternalSignatureProbe {
    private static int order;
    private static int calls;

    private static int record(int i) {
        order = order * 10 + i;
        return i;
    }

    private static int fail() {
        record(9);
        throw new IllegalArgumentException();
    }

    private static long mixed(int a, double unused, long b, Object ignored, int c) {
        calls++;
        return (a * 31L + b) * 31 + c;
    }

    private static int first(int a, int b) { return a; }

    private static long side(int n, long ignored) {
        calls++;
        if (n < 0) return Long.MIN_VALUE;
        return 100L / n;
    }

    private static Object echo(Object value) {
        calls++;
        return value;
    }

    private static long dropped(long n, int ignored) {
        calls++;
        if (n < 0) return n;
        return 100L / n;
    }

    private static Object droppedReference(Object value) {
        calls++;
        return value;
    }

    private static int allUnused(long a, int b) { return ++calls; }

    private static int wideSlots(long a, double b, int c, int d) {
        d++;
        return c + d;
    }

    private static int recurse(int n, int ignored) {
        return n == 0 ? 0 : n + recurse(n - 1, 7);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(mixed(record(1), record(2), record(3), null, record(4)));
        System.out.println(order);
        order = 0;
        try { mixed(record(1), fail(), record(3), null, record(4)); }
        catch (IllegalArgumentException ex) { System.out.println(order); }
        System.out.println(calls);
        order = 0;
        System.out.println(first(record(1), record(2)));
        System.out.println(order);
        side(-1, 5L);
        side(2, 6L);
        try { side(0, 1L); }
        catch (ArithmeticException ex) {
            System.out.println(ex.getStackTrace()[0].getMethodName());
        }
        System.out.println(side(4, 7L));
        echo("discarded");
        System.out.println(echo("used"));
        allUnused(10L, record(3));
        System.out.println(allUnused(20L, record(4)));
        System.out.println(order);
        System.out.println(wideSlots(1L, 2.0, 11, 12));
        System.out.println(recurse(4, 1));
        dropped(-1L, 7);
        dropped(2L, 8);
        droppedReference("value");
        try { dropped(0L, 9); }
        catch (ArithmeticException ex) {
            System.out.println(ex.getStackTrace()[0].getMethodName());
        }
        System.out.println(calls);
        Method m = InternalSignatureProbe.class.getDeclaredMethod("first", int.class, int.class);
        System.out.println(m.invoke(null, 21, 22));
        IntBinaryOperator op = InternalSignatureProbe::first;
        System.out.println(op.applyAsInt(31, 32));
    }
}
