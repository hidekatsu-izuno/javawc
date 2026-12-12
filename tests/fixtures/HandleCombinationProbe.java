import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.MethodType.methodType;

public class HandleCombinationProbe {
    static int trace;
    public static int first(long x) {
        trace = trace * 10 + 1;
        if (x < 0) throw new IllegalStateException();
        return (int) x;
    }
    public static int second(String s) {
        trace = trace * 10 + 2;
        return s.length();
    }
    public static int triple(int a, int b, int c) {
        trace = trace * 10 + 3;
        return 100 * a + 10 * b + c;
    }
    public static int sum(int x, int y) { return x + y; }
    public static void record(int x) { trace = trace * 10 + x; }
    public static long widen(int x) { return 1000L + x; }
    public static int read() { return trace; }
    public static int size(int... values) { return values.length; }

    static MethodHandle find(String name, Class<?> result, Class<?>... params) throws Exception {
        return lookup().findStatic(HandleCombinationProbe.class, name, methodType(result, params));
    }
    static void reject(int op, MethodHandle target, MethodHandle filter) {
        try {
            switch (op) {
                case 0: filterArguments(target, 0, filter); break;
                case 1: filterReturnValue(target, filter); break;
                case 2: collectArguments(target, 1, filter); break;
                case 3: foldArguments(target, filter); break;
                case 4: filterArguments(target, 3, filter); break;
                case 5: filterArguments(target, -1, filter); break;
                case 6: collectArguments(target, -1, filter); break;
                case 7: collectArguments(target, 3, filter); break;
                default: throw new AssertionError();
            }
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException | IndexOutOfBoundsException e) {
            System.out.println(e.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle first = find("first", int.class, long.class);
        MethodHandle second = find("second", int.class, String.class);
        MethodHandle triple = find("triple", int.class, int.class, int.class, int.class);
        MethodHandle sum = find("sum", int.class, int.class, int.class);
        MethodHandle record = find("record", void.class, int.class);
        MethodHandle read = find("read", int.class);
        MethodHandle widen = find("widen", long.class, int.class);
        MethodHandle[] filters = {first, null, second};
        MethodHandle input = filterArguments(triple, 0, filters);
        filters[0] = null;
        System.out.println((int) input.invokeExact(4L, 2, "xyz"));
        System.out.println(trace);
        trace = 0;
        try {
            System.out.println((int) input.invokeExact(-1L, 2, "xyz"));
        } catch (IllegalStateException e) {
            System.out.println(trace);
        }
        trace = 0;
        MethodHandle both = filterReturnValue(input, widen);
        System.out.println((long) both.invokeExact(2L, 1, "ok"));
        System.out.println(trace);
        trace = 0;
        MethodHandle repeated = filterArguments(triple, 1, first, first);
        System.out.println((int) repeated.invokeExact(1, 2L, 3L));
        System.out.println(trace);
        trace = 0;
        System.out.println((int) filterReturnValue(record, read).invokeExact(7));
        filterReturnValue(sum, record).invokeExact(1, 2);
        System.out.println(trace);
        System.out.println((int) collectArguments(triple, 1, sum).invokeExact(2, 4, 1, 3));
        System.out.println((int) collectArguments(sum, 0, constant(int.class, 9)).invokeExact(3));
        trace = 0;
        System.out.println((int) collectArguments(sum, 2, record).invokeExact(2, 9, 4));
        System.out.println(trace);
        System.out.println((int) foldArguments(triple, sum).invokeExact(2, 5));
        System.out.println((int) foldArguments(sum, record).invokeExact(2, 5));
        System.out.println(trace);
        MethodHandle size = find("size", int.class, int[].class);
        System.out.println(filterArguments(size, 0, (MethodHandle) null) == size);
        System.out.println(filterArguments(size, 0, identity(int[].class)).isVarargsCollector());
        System.out.println((long) filterReturnValue(size, widen).invokeExact(new int[] {1, 2}));
        reject(0, triple, sum);
        reject(0, triple, record);
        reject(0, triple, widen);
        reject(1, triple, sum);
        reject(1, triple, first);
        reject(1, record, first);
        reject(1, triple, null);
        reject(2, triple, widen);
        reject(3, triple, first);
        reject(3, sum, sum);
        reject(4, triple, first);
        reject(5, triple, first);
        reject(6, triple, first);
        reject(6, triple, record);
        reject(7, triple, first);
        reject(2, read, first);
    }
}
