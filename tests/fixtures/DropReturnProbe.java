import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DropReturnProbe {
    static int calls;
    public static long record(double value) {
        calls++;
        if (value < 0) throw new IllegalStateException("negative");
        return (long) value;
    }
    public static String first(String... args) { calls++; return args[0]; }
    public static void count(int... args) { calls += args.length; }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle action = MethodHandles.dropReturn(lookup.findStatic(DropReturnProbe.class,
                "record", MethodType.methodType(long.class, double.class)));
        System.out.println(action.type().returnType() == void.class);
        action.invokeExact(2.0);
        System.out.println(action.invokeWithArguments(5.0) == null);
        try {
            action.invokeExact(-1.0);
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(calls);
        MethodHandle first = MethodHandles.dropReturn(lookup.findStatic(DropReturnProbe.class,
                "first", MethodType.methodType(String.class, String[].class)));
        System.out.println(first.isVarargsCollector());
        first.invokeExact(new String[]{"test"});
        MethodHandle count = lookup.findStatic(DropReturnProbe.class, "count",
                MethodType.methodType(void.class, int[].class));
        System.out.println(MethodHandles.dropReturn(count) == count);
        MethodHandles.dropReturn(count).invoke(1, 2);
        System.out.println(calls);
        try {
            MethodHandles.dropReturn(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
