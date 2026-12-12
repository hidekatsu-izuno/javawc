import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class AsTypeProbe {
    static int calls;
    public static long count(long value) { calls++; return value + 1; }
    public static void touch() { calls++; }
    public static int sum(int... values) {
        int result = 0;
        for (int v : values) result += v;
        return result;
    }
    static void reject(MethodHandle handle, MethodType type) {
        try {
            handle.asType(type);
            System.out.println("accepted");
        } catch (WrongMethodTypeException expected) {
            System.out.println("rejected " + calls);
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle count = lookup.findStatic(AsTypeProbe.class, "count",
                MethodType.methodType(long.class, long.class));
        System.out.println(count.asType(count.type()) == count);
        MethodType widened = MethodType.methodType(double.class, int.class);
        MethodHandle first = count.asType(widened);
        System.out.println(first == count.asType(widened));
        System.out.println(first.type() == widened);
        System.out.println((double) first.invokeExact(41));
        reject(count, MethodType.methodType(int.class, int.class));
        reject(count, MethodType.methodType(int.class));
        reject(count, MethodType.methodType(long.class, double.class));
        reject(count, MethodType.methodType(long.class, String.class));
        reject(count, MethodType.methodType(String.class, long.class));
        MethodHandle boxed = count.asType(MethodType.methodType(Number.class, Object.class));
        System.out.println((Number) boxed.invokeExact((Object) Integer.valueOf(7)));
        try {
            boxed.invoke((Object) "wrong");
        } catch (ClassCastException expected) { System.out.println("cast " + calls); }
        try {
            boxed.invokeExact((Object) null);
        } catch (WrongMethodTypeException expected) { System.out.println("exact " + calls); }
        try {
            boxed.invoke((Object) null);
        } catch (NullPointerException expected) { System.out.println("null " + calls); }
        MethodHandle id = MethodHandles.identity(Object.class);
        MethodHandle asLong = id.asType(MethodType.methodType(Object.class, long.class));
        Object[] argsArray = {7};
        System.out.println(asLong.invokeWithArguments(argsArray).getClass().getName());
        System.out.println(argsArray[0].getClass().getName());
        MethodHandle twice = asLong.asType(MethodType.methodType(Object.class, int.class));
        System.out.println(((Object) twice.invokeExact(9)).getClass().getName());
        MethodHandle intermediate = MethodHandles.identity(int.class)
                .asType(MethodType.methodType(long.class, int.class))
                .asType(MethodType.methodType(Object.class, int.class));
        System.out.println(((Object) intermediate.invokeExact(12)).getClass().getName());
        MethodHandle text = id.asType(MethodType.methodType(String.class, Object.class));
        System.out.println((String) text.invokeExact((Object) "ok"));
        try {
            text.invoke(13);
        } catch (ClassCastException expected) { System.out.println("bad result"); }
        MethodHandle touch = lookup.findStatic(AsTypeProbe.class, "touch",
                MethodType.methodType(void.class));
        System.out.println((long) touch.asType(MethodType.methodType(long.class)).invokeExact());
        System.out.println((String) touch.asType(MethodType.methodType(String.class)).invokeExact() == null);
        count.asType(MethodType.methodType(void.class, int.class)).invokeExact(4);
        System.out.println(calls);
        MethodHandle sum = lookup.findStatic(AsTypeProbe.class, "sum",
                MethodType.methodType(int.class, int[].class));
        System.out.println(sum == sum.asType(sum.type()));
        MethodHandle pair = sum.asType(MethodType.methodType(long.class, int.class, byte.class));
        System.out.println(pair.isVarargsCollector());
        System.out.println((long) pair.invokeExact(7, (byte) 3));
        System.out.println((int) sum.asType(MethodType.methodType(int.class)).invokeExact());
        MethodHandle adapted = MethodHandles.identity(String.class)
                .asType(MethodType.methodType(Object.class, Object.class));
        System.out.println((Object) adapted.bindTo("bound").invokeExact());
        try {
            id.asType(null);
        } catch (NullPointerException expected) { System.out.println("null type"); }
    }
}
