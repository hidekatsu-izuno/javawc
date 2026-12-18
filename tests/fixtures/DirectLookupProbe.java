import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DirectLookupProbe {
    private static int calls;
    private static int argument() { return ++calls; }
    private static int twice(int n) { return 2 * n; }
    private static long widen(int n) { return n + 100L; }
    private static int value() { return calls; }

    public static void main(String[] args) throws Throwable {
        int sum = 0;
        for (int n = 0; n < 128; n++) {
            sum += (int) MethodHandles.lookup().findStatic(DirectLookupProbe.class, "twice",
                    MethodType.methodType(int.class, int.class)).invokeExact(argument());
        }
        System.out.println(sum);
        System.out.println((long) MethodHandles.lookup().findStatic(DirectLookupProbe.class, "widen",
                MethodType.methodType(long.class, int.class)).invokeExact(sum));
        System.out.println((int) MethodHandles.lookup().findStatic(DirectLookupProbe.class, "value",
                MethodType.methodType(int.class)).invokeExact());
    }
}
