import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;

public class IteratedLoopProbe {
    static int trace;
    public static Iterator<Integer> source(List<Integer> values) {
        trace = trace * 10 + 1;
        return values.iterator();
    }
    public static long init() { trace = trace * 10 + 2; return 10L; }
    public static long sum(long state, long value) { return state + value; }
    public static long scale(long state, long value, List<Integer> values, int factor) {
        return state + value * factor + values.size();
    }
    public static String join(String state, String value) { return state + value; }
    public static void visit(int value) {
        if (value < 0) throw new IllegalStateException("negative");
        trace = trace * 10 + value;
    }
    public static void bad(int value, int ignored) {}
    public static Iterator<Integer> missing() { return null; }

    static MethodHandle find(String name, Class<?> result, Class<?>... args) throws Exception {
        return MethodHandles.lookup().findStatic(IteratedLoopProbe.class, name,
                MethodType.methodType(result, args));
    }
    static void reject(MethodHandle source, MethodHandle init, MethodHandle body) {
        try {
            MethodHandles.iteratedLoop(source, init, body);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException ex) {
            System.out.println(ex.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle source = find("source", Iterator.class, List.class);
        MethodHandle init = find("init", long.class);
        MethodHandle sum = find("sum", long.class, long.class, long.class);
        MethodHandle scale = find("scale", long.class, long.class, long.class, List.class, int.class);
        MethodHandle inferred = MethodHandles.iteratedLoop(null, null, sum);
        List<Integer> values = List.of(1, 2, 3);
        System.out.println((long) inferred.invokeExact((Iterable<?>) values));
        System.out.println(inferred.invokeWithArguments((Object) List.of()));
        MethodHandle explicit = MethodHandles.iteratedLoop(source, init, sum);
        System.out.println((long) explicit.invokeExact(values));
        System.out.println(trace);
        trace = 0;
        System.out.println((long) explicit.invokeExact(List.of()));
        System.out.println(trace);
        System.out.println((long) MethodHandles.iteratedLoop(null, null, scale).invokeExact(values, 3));
        System.out.println((long) MethodHandles.iteratedLoop(source, init, scale).invokeExact(values, 2));
        MethodHandle join = find("join", String.class, String.class, String.class);
        MethodHandle strings = MethodHandles.iteratedLoop(null, MethodHandles.constant(String.class, "x"), join);
        System.out.println(strings.invokeWithArguments((Object) Arrays.asList("a", null, "b")));
        try {
            strings.invokeWithArguments((Object) values);
        } catch (ClassCastException ex) {
            System.out.println("bad element");
        }
        MethodHandle visit = find("visit", void.class, int.class);
        trace = 0;
        try {
            MethodHandles.iteratedLoop(null, null, visit).invokeWithArguments((Object) List.of(4, 2, -1, 9));
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(trace);
        trace = 0;
        try {
            MethodHandles.iteratedLoop(find("missing", Iterator.class), init, sum).invokeWithArguments();
        } catch (NullPointerException ex) {
            System.out.println(trace);
        }
        reject(null, null, null);
        reject(init, null, sum);
        reject(source, init, visit);
        reject(null, null, find("bad", void.class, int.class, int.class));
        reject(null, null, MethodHandles.identity(int.class));
        reject(null, null, MethodHandles.constant(int.class, 1));
        reject(MethodHandles.dropArguments(find("missing", Iterator.class), 0, String.class), init, scale);
    }
}
