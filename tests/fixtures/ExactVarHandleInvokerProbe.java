import java.lang.invoke.*;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.VarHandle.AccessMode.GET;

public class ExactVarHandleInvokerProbe {
    public static void main(String[] args) throws Throwable {
        VarHandle exact = arrayElementVarHandle(int[].class).withInvokeExactBehavior();
        MethodHandle read = varHandleInvoker(GET, MethodType.methodType(long.class, Object.class, int.class));
        int[] a = {42};
        try {
            System.out.println((long) read.invokeExact(exact, (Object) a, 0));
        } catch (WrongMethodTypeException expected) { System.out.println("exact receiver"); }
        System.out.println((long) read.invokeExact(exact.withInvokeBehavior(), (Object) a, 0));
        System.out.println((int) varHandleInvoker(GET, exact.accessModeType(GET)).invokeExact(exact, a, 0));
    }
}
