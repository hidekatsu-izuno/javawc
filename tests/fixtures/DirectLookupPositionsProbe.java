import java.lang.invoke.*;

public class DirectLookupPositionsProbe {
    private static int order;
    private static int mark(int n) { order = order * 10 + n; return n; }
    private static int plus(int n) { return n + 3; }
    private static int twice(int n) { return n * 2; }

    private static int middle(long a, double b, int[] array, MethodHandle h, int c) throws Throwable {
        return (int) h.invokeExact((int) (a + b) + array[0] + c);
    }
    // Removing h from the parameter list must not resolve this overload.
    private static int middle(long a, double b, int[] array, int c) {
        throw new AssertionError();
    }
    private static int last(String s, long value, MethodHandle h) throws Throwable {
        return (int) h.invokeExact(s.length() + (int) value);
    }
    private static int pair(MethodHandle left, double value, MethodHandle right) throws Throwable {
        int intermediate = (int) left.invokeExact((int) value);
        return (int) right.invokeExact(intermediate);
    }
    private static void run() throws Throwable {
        int[] array = { 7 };
        MethodHandle a = MethodHandles.lookup().findStatic(DirectLookupPositionsProbe.class,
                "plus", MethodType.methodType(int.class, int.class));
        MethodHandle b = MethodHandles.lookup().findStatic(DirectLookupPositionsProbe.class,
                "twice", MethodType.methodType(int.class, int.class));
        System.out.println(middle(mark(1), mark(2), array, a, mark(3)));
        System.out.println(last("abc", mark(4), MethodHandles.lookup().findStatic(
                DirectLookupPositionsProbe.class, "plus", MethodType.methodType(int.class, int.class))));
        System.out.println(pair(a, mark(5), b));
        System.out.println(pair(b, mark(6), a));
        System.out.println(pair(a, mark(7), a));
        System.out.println(order);
    }
    public static void main(String[] args) throws Throwable { run(); }
}
