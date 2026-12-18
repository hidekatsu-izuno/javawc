import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DirectLookupReuseProbe {
    private static int calls;
    private static int add(int a, int b) { calls++; return a + b; }
    private static int step() { return ++calls; }

    private static int run(int n) throws Throwable {
        MethodHandle sum = MethodHandles.lookup().findStatic(DirectLookupReuseProbe.class,
                "add", MethodType.methodType(int.class, int.class, int.class));
        int total = 0;
        for (int i = 0; i < n; i++) {
            if ((i & 1) == 0) total = (int) sum.invokeExact(total, step());
            else total = (int) sum.invokeExact(total, i);
        }
        return (int) sum.invokeExact(total, n);
    }
    public static void main(String[] args) throws Throwable {
        System.out.println(run(0));
        System.out.println(run(128));
        System.out.println(calls);
    }
}
