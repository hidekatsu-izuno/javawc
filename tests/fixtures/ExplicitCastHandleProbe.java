import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class ExplicitCastHandleProbe {
    static int calls;
    public static void touch() { calls++; }
    public static int count(int... values) { calls++; return values.length; }

    static MethodHandle adapt(Class<?> target, Class<?> result, Class<?> arg) {
        return MethodHandles.explicitCastArguments(MethodHandles.identity(target),
                MethodType.methodType(result, arg));
    }

    public static void main(String[] args) throws Throwable {
        MethodHandle narrow = adapt(byte.class, int.class, int.class);
        System.out.println((int) narrow.invokeExact(255));
        System.out.println((long) narrow.asType(MethodType.methodType(long.class, short.class))
                .invokeExact((short) 130));
        MethodHandle bit = adapt(int.class, boolean.class, long.class);
        MethodHandle bool = adapt(boolean.class, long.class, long.class);
        for (long v : new long[] { -3, 2, 257 }) {
            System.out.println((boolean) bit.invokeExact(v));
            System.out.println((long) bool.invokeExact(v));
        }
        MethodHandle decimal = adapt(double.class, int.class, double.class);
        System.out.println((int) decimal.invokeExact(Double.NaN));
        System.out.println((int) decimal.invokeExact(Double.POSITIVE_INFINITY));
        MethodHandle unbox = adapt(int.class, int.class, Object.class);
        MethodHandle result = adapt(Object.class, int.class, Object.class);
        for (Object v : new Object[] {null, 'A', true, 7.9, 4294967297L}) {
            System.out.println((int) unbox.invokeExact(v));
            System.out.println((int) result.invokeExact(v));
        }
        System.out.println((int) unbox.bindTo(null).invokeExact());
        for (MethodHandle h : new MethodHandle[] {unbox, result}) {
            try {
                System.out.println((int) h.invokeExact((Object) "wrong"));
            } catch (ClassCastException expected) {
                System.out.println("bad wrapper " + expected.getMessage());
            }
        }
        Object token = "token";
        MethodHandle unchecked = adapt(Object.class, Runnable.class, Object.class);
        Object ref = (Runnable) unchecked.invokeExact(token);
        System.out.println(ref == token);
        try {
            System.out.println((Number) adapt(Object.class, Number.class, Object.class).invokeExact(token));
        } catch (ClassCastException expected) {
            System.out.println("bad reference " + expected.getMessage());
        }
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle touch = lookup.findStatic(ExplicitCastHandleProbe.class, "touch",
                MethodType.methodType(void.class));
        System.out.println((long) MethodHandles.explicitCastArguments(touch,
                MethodType.methodType(long.class)).invokeExact());
        MethodHandle count = lookup.findStatic(ExplicitCastHandleProbe.class, "count",
                MethodType.methodType(int.class, int[].class));
        System.out.println(MethodHandles.explicitCastArguments(count, count.type()) == count);
        MethodHandle discard = MethodHandles.explicitCastArguments(count,
                MethodType.methodType(void.class, Object.class));
        System.out.println(discard.isVarargsCollector());
        discard.invokeExact((Object) new int[] {1, 2});
        try {
            MethodHandles.explicitCastArguments(count, touch.type());
            System.out.println("accepted");
        } catch (WrongMethodTypeException expected) {
            System.out.println("rejected " + calls);
        }
    }
}
