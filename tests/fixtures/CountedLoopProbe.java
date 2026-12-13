import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class CountedLoopProbe {
    static int trace;
    public static int start(int from) { trace = trace * 10 + 3; return from; }
    public static int end(int from, int to) { trace = trace * 10 + 1; return to; }
    public static long init() { trace = trace * 10 + 2; return 10L; }
    public static long add(long sum, int index, int from, int to, long factor) {
        if (index == 4) throw new IllegalStateException("index four");
        return sum + index * factor;
    }
    public static int sum(int value, int index) { return value + index; }
    public static void visit(int index) { trace = trace * 10 + index; }
    public static String text(String value, int index) { return value + index; }

    static MethodHandle find(String name, Class<?> result, Class<?>... args) throws Exception {
        return MethodHandles.lookup().findStatic(CountedLoopProbe.class, name,
                MethodType.methodType(result, args));
    }

    static void reject(MethodHandle start, MethodHandle end, MethodHandle init, MethodHandle body) {
        try {
            MethodHandles.countedLoop(start, end, init, body);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandle start = find("start", int.class, int.class);
        MethodHandle end = find("end", int.class, int.class, int.class);
        MethodHandle init = find("init", long.class);
        MethodHandle add = find("add", long.class, long.class, int.class, int.class, int.class, long.class);
        MethodHandle range = MethodHandles.countedLoop(start, end, init, add);
        System.out.println((long) range.invokeExact(-2, 4, 3L));
        System.out.println(trace);
        trace = 0;
        System.out.println(range.invokeWithArguments(9, 1, 2L));
        System.out.println(trace);
        try {
            range.invokeWithArguments(3, 5, 1L);
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        MethodHandle sum = find("sum", int.class, int.class, int.class);
        MethodHandle shortBody = MethodHandles.countedLoop(start, end, null, sum);
        System.out.println((int) shortBody.invokeExact(2, 6));
        MethodHandle three = MethodHandles.constant(int.class, 3);
        System.out.println((int) MethodHandles.countedLoop(three, null, sum).invokeExact());
        MethodHandle identity = MethodHandles.identity(int.class);
        MethodHandle dynamic = MethodHandles.countedLoop(identity, null, sum);
        System.out.println((int) dynamic.invokeExact(12000));
        System.out.println((int) dynamic.invokeExact(-1));
        MethodHandle visit = find("visit", void.class, int.class);
        trace = 0;
        MethodHandles.countedLoop(three, null, visit).invokeExact();
        System.out.println(trace);
        MethodHandle text = find("text", String.class, String.class, int.class);
        System.out.println((String) MethodHandles.countedLoop(three, null, text).invokeExact());
        reject(null, end, init, add);
        reject(start, null, init, add);
        reject(start, end, init, null);
        reject(init, end, init, add);
        reject(start, init, init, add);
        reject(start, end, three, add);
        reject(three, three, null, identity);
        reject(three, three, null, MethodHandles.dropArguments(three, 0, int.class, long.class));
        reject(MethodHandles.dropArguments(three, 0, String.class), end, init, add);
    }
}
