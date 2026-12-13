import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import static java.lang.invoke.VarHandle.AccessMode.*;

public class ExactVarHandleToMethodProbe {
    public static void main(String[] args) throws Throwable {
        VarHandle exact = MethodHandles.arrayElementVarHandle(int[].class).withInvokeExactBehavior();
        int[] values = {1};
        exact.toMethodHandle(SET).invokeExact(values, 0, 42);
        MethodHandle get = exact.toMethodHandle(GET).bindTo(values);
        System.out.println((int) get.invokeExact(0));
        System.out.println((long) get.asType(MethodType.methodType(long.class, byte.class)).invokeExact((byte) 0));
        System.out.println(exact.hasInvokeExactBehavior());
    }
}
