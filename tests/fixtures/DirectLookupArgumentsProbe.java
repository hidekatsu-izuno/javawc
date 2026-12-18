import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DirectLookupArgumentsProbe {
    private static int calls;
    private static int argument() { return ++calls; }
    private static String join(String s, int first, int second, long end) {
        return s + first + ":" + second + ":" + end;
    }
    private static Object first(Object x, Object y) { return x; }
    private static void count(double a, float b) { calls += (int) (a + b); }

    public static void main(String[] args) throws Throwable {
        String prefix = "start=";
        System.out.println((String) MethodHandles.lookup().findStatic(DirectLookupArgumentsProbe.class,
                "join", MethodType.methodType(String.class, String.class, int.class, int.class, long.class))
                .invokeExact(prefix, argument(), argument(), 7L));
        Object obj = prefix;
        Object result = (Object) MethodHandles.lookup().findStatic(DirectLookupArgumentsProbe.class,
                "first", MethodType.methodType(Object.class, new Class<?>[]{Object.class, Object.class}))
                .invokeExact(obj, (Object) null);
        System.out.println(obj == result);
        MethodHandle countHandle = MethodHandles.lookup().findStatic(DirectLookupArgumentsProbe.class, "count",
                MethodType.methodType(void.class, double.class, float.class));
        countHandle.invokeExact(1.0, 2.0f);
        System.out.println(calls);
    }
}
