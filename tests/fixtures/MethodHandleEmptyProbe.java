import java.lang.invoke.*;

public class MethodHandleEmptyProbe {
    public static void main(String[] args) throws Throwable {
        MethodHandle empty = MethodHandles.empty(MethodType.methodType(double.class, String.class));
        System.out.println((double) empty.invokeExact("a"));
        System.out.println(MethodHandles.zero(String.class).invokeWithArguments() == null);
        System.out.println((boolean) MethodHandles.zero(boolean.class).invokeExact());
        MethodHandles.zero(void.class).invokeExact();
    }
}
