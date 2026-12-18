import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DirectLookupExpressionProbe {
    private static int calls;
    private static int mark(int i) { calls++; return i + calls; }
    private static long subtract(long x, long y) { System.out.println("target"); return x - y; }
    private static long expression(int[] values, int denominator) throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(DirectLookupExpressionProbe.class,
                "subtract", MethodType.methodType(long.class, long.class, long.class));
        return (long) h.invokeExact((long) (mark(values[0]) + 4),
                ((long) mark(values.length) << 2) / denominator);
    }
    private static char narrow(byte b, short s, char c, boolean add) {
        return (char) (add ? c + b + s : c);
    }
    private static char convert(int b, int s, int c) throws Throwable {
        return (char) MethodHandles.lookup().findStatic(DirectLookupExpressionProbe.class,
                "narrow", MethodType.methodType(char.class, byte.class, short.class, char.class, boolean.class))
                .invokeExact((byte) b, (short) s, (char) c, true);
    }
    public static void main(String[] args) throws Throwable {
        System.out.println((int) convert(255, 65534, 65537));
        int[] data = {19};
        System.out.println(expression(data, 2));
        try { expression(data, 0); }
        catch (ArithmeticException e) { System.out.println(e.getClass().getName()); }
        try { expression(null, 1); }
        catch (NullPointerException e) { System.out.println(e.getClass().getName()); }
        System.out.println(calls);
    }
}
