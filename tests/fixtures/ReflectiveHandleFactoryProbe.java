import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.reflect.Method;

public class ReflectiveHandleFactoryProbe {
    public static int pair(int a, int b) {
        return a * 10 + b;
    }

    // Only reachable through Method.invoke, after the first handle call.
    public static MethodHandle reverse(MethodHandle target) {
        return MethodHandles.permuteArguments(target, target.type(), 1, 0);
    }

    public static void main(String[] args) throws Throwable {
        MethodHandle target = MethodHandles.lookup().findStatic(ReflectiveHandleFactoryProbe.class,
                "pair", MethodType.methodType(int.class, int.class, int.class));
        System.out.println((int) target.invokeExact(2, 9));
        Method factory = ReflectiveHandleFactoryProbe.class.getMethod("reverse", MethodHandle.class);
        MethodHandle reversed = (MethodHandle) factory.invoke(null, target);
        System.out.println((int) reversed.invokeExact(2, 9));
    }
}
