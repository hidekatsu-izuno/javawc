import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class VarargsHandleProbe {
    static String[] original = {"a", "b"};
    public static String words(String prefix, String... values) {
        return prefix + (values == null ? "null" : values == original ? "same" : "count=" + values.length);
    }
    public static String objects(Object... values) {
        if (values == null) return "null";
        if (values == original) return "same";
        return values.length + ":" + (values.length == 1 && values[0] == original);
    }
    public long sum(int start, long... values) {
        long result = start;
        for (long value : values) result += value;
        return result;
    }
    static void attempt(MethodHandle handle, Object... args) throws Throwable {
        try {
            System.out.println(handle.invokeWithArguments(args));
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle words = lookup.findStatic(VarargsHandleProbe.class, "words",
                MethodType.methodType(String.class, String.class, String[].class));
        System.out.println((String) words.invokeExact("a", original));
        System.out.println((String) words.invoke("b", original));
        System.out.println((String) words.invoke("c"));
        System.out.println((String) words.invoke("d", "one", "two", "three"));
        System.out.println((String) words.invoke("e", (String[]) null));
        System.out.println((String) words.invoke("f", (String) null));
        attempt(words, "g");
        attempt(words, "h", "one", "two");
        attempt(words, "i", original);
        attempt(words);
        attempt(words, "j", 42);
        MethodHandle objects = lookup.findStatic(VarargsHandleProbe.class, "objects",
                MethodType.methodType(String.class, Object[].class));
        System.out.println((String) objects.invoke(original));
        System.out.println((String) objects.invoke((Object) original));
        attempt(objects, (Object) original);
        attempt(objects, (Object[]) null);
        try {
            String unexpected = (String) objects.invokeExact(original);
            System.out.println(unexpected);
        } catch (WrongMethodTypeException expected) {
            System.out.println("exact");
        }
        MethodHandle sum = lookup.findVirtual(VarargsHandleProbe.class, "sum",
                MethodType.methodType(long.class, int.class, long[].class));
        VarargsHandleProbe receiver = new VarargsHandleProbe();
        System.out.println((long) sum.invoke(receiver, 1, 2, 3L, (byte) 4));
        System.out.println((long) sum.invoke(receiver, 10));
        System.out.println((long) sum.invoke(receiver, 1, Integer.valueOf(2), (Number) 3L));
        System.out.println(sum.invokeWithArguments(java.util.Arrays.asList(receiver, 3, 7, 11L)));
        try {
            sum.invokeWithArguments((java.util.List<?>) null);
        } catch (NullPointerException expected) {
            System.out.println("null list");
        }
        try {
            sum.invoke(receiver, 1, 2.0);
        } catch (WrongMethodTypeException expected) {
            System.out.println("narrowing");
        }
        try {
            sum.invoke(receiver, 1, (Integer) null, "wrong");
        } catch (WrongMethodTypeException expected) {
            System.out.println("incompatible signature");
        }
        try {
            sum.invoke(receiver, 1, (Object) "wrong");
        } catch (ClassCastException expected) {
            System.out.println("incompatible value");
        }
        try {
            sum.invoke(receiver, 1, (Integer) null);
        } catch (NullPointerException expected) {
            System.out.println("null wrapper");
        }
        attempt(sum, receiver, 3, 7, 11L);
        attempt(sum, receiver, 1, (Object) null);
        attempt(sum, receiver, 1, "wrong");
        attempt(sum, receiver, 1, 3.0);
        MethodHandle fixed = words.asFixedArity();
        System.out.println(fixed.type() == words.type());
        System.out.println(fixed.isVarargsCollector());
        System.out.println(fixed.asFixedArity() == fixed);
        attempt(fixed, "k", original);
        attempt(fixed, "l", "one", "two");
    }
}
