import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DirectLookupForwardProbe {
    private static int calls;
    private static long plus(long n, int i) { calls++; return n + i; }
    private static long minus(long n, int i) { calls++; return n - i; }
    private static long reduce(MethodHandle h, long start, int limit) throws Throwable {
        long value = start;
        for (int i = 1; i <= limit; i++) value = (long) h.invokeExact(value, i);
        return (long) h.invokeExact(value, 1);
    }
    private static int fail(int n) { throw new IllegalStateException("target"); }
    private static int apply(MethodHandle h, int n) throws Throwable {
        return (int) h.invokeExact(n + 1);
    }
    private static int runFailure() throws Throwable {
        return apply(MethodHandles.lookup().findStatic(DirectLookupForwardProbe.class,
                "fail", MethodType.methodType(int.class, int.class)), 3);
    }
    private static void run() throws Throwable {
        MethodHandle plus = MethodHandles.lookup().findStatic(DirectLookupForwardProbe.class,
                "plus", MethodType.methodType(long.class, long.class, int.class));
        System.out.println(reduce(plus, 1L, 12));
        System.out.println(reduce(plus, 10L, 0));
        System.out.println((long) plus.invokeExact(8L, 9));
        System.out.println(reduce(MethodHandles.lookup().findStatic(DirectLookupForwardProbe.class,
                "minus", MethodType.methodType(long.class, long.class, int.class)), 80L, 12));
        System.out.println(calls);
    }
    public static void main(String[] args) throws Throwable {
        run();
        try { runFailure(); }
        catch (IllegalStateException ex) {
            for (StackTraceElement e : ex.getStackTrace()) {
                if (e.getClassName().equals("DirectLookupForwardProbe")) System.out.println(e.getMethodName());
            }
        }
    }
}
