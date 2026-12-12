import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class ArrayHandleProbe {
    public static long difference(long a, long b) { return a - b; }
    public static String join(String... words) { return words.length + "/" + words[0]; }
    static void spread(MethodHandle handle, int[] args) throws Throwable {
        try {
            System.out.println((long) handle.invokeExact(args));
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle id = MethodHandles.identity(Object.class);
        MethodHandle pair = id.asCollector(int[].class, 2);
        System.out.println(pair.type() == MethodType.methodType(Object.class, int.class, int.class));
        int[] values = (int[]) pair.invoke(3, (short) 4);
        System.out.println(values[0] + ":" + values[1]);
        int[] empty = (int[]) id.asCollector(int[].class, 0).invokeWithArguments((Object[]) null);
        System.out.println(empty.length);
        MethodHandle diff = MethodHandles.lookup().findStatic(ArrayHandleProbe.class, "difference",
                MethodType.methodType(long.class, long.class, long.class));
        MethodHandle spread = diff.asSpreader(int[].class, 2);
        System.out.println(spread.type() == MethodType.methodType(long.class, int[].class));
        spread(spread, new int[]{13, 6});
        spread(spread, new int[]{3});
        spread(spread, new int[]{3, 1, 2});
        spread(spread, null);
        MethodHandle objects = diff.asSpreader(Object[].class, 2);
        System.out.println((long) objects.invokeExact(new Object[]{10, 6L}));
        try {
            objects.invokeExact(new Object[]{"bad", 6L});
        } catch (WrongMethodTypeException expected) { System.out.println("exact"); }
        try {
            System.out.println((long) objects.invokeExact(new Object[]{"bad", 6L}));
        } catch (ClassCastException expected) { System.out.println("element"); }
        MethodHandle zero = diff.asSpreader(Object[].class, 0);
        System.out.println((long) zero.invokeExact(8L, 3L, (Object[]) null));
        try {
            zero.invoke(1L, 2L, new Object[]{0});
        } catch (IllegalArgumentException expected) { System.out.println("length"); }
        MethodHandle join = MethodHandles.lookup().findStatic(ArrayHandleProbe.class, "join",
                MethodType.methodType(String.class, String[].class));
        MethodHandle words = join.asCollector(String[].class, 2);
        System.out.println(words.isVarargsCollector());
        System.out.println((String) words.invokeExact("first", "second"));
        System.out.println((String) words.asSpreader(String[].class, 2).invokeExact(new String[]{"a", "b"}));
        try {
            diff.asSpreader(double[].class, 2);
        } catch (WrongMethodTypeException expected) { System.out.println("narrow"); }
        try {
            diff.asCollector(int[].class, 2);
        } catch (IllegalArgumentException expected) { System.out.println("primitive"); }
        try {
            id.asCollector(String.class, 2);
        } catch (RuntimeException expected) { System.out.println(expected.getClass().getName()); }
        try {
            join.asCollector(String.class, 2);
        } catch (IllegalArgumentException expected) { System.out.println("regular array"); }
        try {
            MethodHandles.identity(int.class).asCollector(Object[].class, 1);
        } catch (WrongMethodTypeException expected) { System.out.println("primitive identity"); }
        MethodHandle badCast = MethodHandles.identity(String.class).asCollector(Object[].class, 1);
        try {
            badCast.invoke("value");
        } catch (ClassCastException expected) { System.out.println("array cast"); }
        try {
            id.asCollector(long[].class, 128);
        } catch (IllegalArgumentException expected) { System.out.println("slots"); }
        try {
            diff.asSpreader(int[].class, 3);
        } catch (IllegalArgumentException expected) { System.out.println("arity"); }
    }
}
