import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class WithVarargsProbe {
    public static int length(int[] numbers) { return numbers.length; }
    public static void main(String[] args) throws Throwable {
        MethodHandle fixed = MethodHandles.lookup().findStatic(WithVarargsProbe.class, "length",
                MethodType.methodType(int.class, int[].class));
        MethodHandle collector = fixed.withVarargs(true);
        System.out.println(collector.isVarargsCollector());
        System.out.println(collector.withVarargs(true) == collector);
        System.out.println(collector.withVarargs(false) == fixed);
        System.out.println(fixed.withVarargs(false) == fixed);
        System.out.println((int) collector.invoke(1, 2, 3));
        System.out.println((int) collector.invokeExact(new int[] { 11, 12 }));
        try {
            MethodHandles.identity(String.class).withVarargs(true);
        } catch (IllegalArgumentException invalid) {
            System.out.println("invalid");
        }
    }
}
