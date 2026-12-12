import java.lang.invoke.*;

public class MethodHandleProbe {
    public static void main(String[] args) throws Throwable {
        MethodHandle one = MethodHandles.constant(int.class, (byte) 1);
        System.out.println(one.type() == MethodType.methodType(int.class));
        System.out.println(one.isVarargsCollector());
        System.out.println((int) one.invokeExact());
        System.out.println((long) one.invoke());
        System.out.println(one.invokeWithArguments());
        MethodHandle id = MethodHandles.identity(long.class);
        System.out.println(id);
        System.out.println((long) id.invokeExact(101L));
        System.out.println((long) id.invoke(22));
        System.out.println(id.invokeWithArguments(42));
        Object token = new Object();
        System.out.println(MethodHandles.identity(Object.class).invokeExact(token) == token);
        MethodHandle text = MethodHandles.constant(String.class, "hello");
        System.out.println((String) text.invokeExact());
        try {
            Object ignored = text.invokeExact();
        } catch (WrongMethodTypeException e) { System.out.println("wrong return"); }
        try {
            long ignored = (long) id.invokeExact(9);
        } catch (WrongMethodTypeException e) { System.out.println("wrong parameter"); }
        try {
            id.invokeWithArguments();
        } catch (WrongMethodTypeException e) { System.out.println("arity"); }
        try {
            MethodHandles.identity(void.class);
        } catch (IllegalArgumentException e) { System.out.println("void"); }
    }
}
