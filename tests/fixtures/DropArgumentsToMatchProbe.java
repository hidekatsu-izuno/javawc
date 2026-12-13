import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.Arrays;
import java.util.List;

public class DropArgumentsToMatchProbe {
    public static long combine(int a, long b, String c) { return a * b + c.length(); }
    public static int size(int... values) { return values.length; }

    static void check(MethodHandle target, int skip, List<Class<?>> types, int pos) {
        try {
            MethodHandles.dropArgumentsToMatch(target, skip, types, pos);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle target = lookup.findStatic(DropArgumentsToMatchProbe.class, "combine",
                MethodType.methodType(long.class, int.class, long.class, String.class));
        Class<?>[] types = {double.class, long.class, String.class, boolean.class};
        MethodHandle adapted = MethodHandles.dropArgumentsToMatch(target, 1, Arrays.asList(types), 1);
        types[1] = void.class;
        System.out.println((long) adapted.invokeExact(4, 3.5, 10L, "xx", true));
        System.out.println(adapted.invokeWithArguments(5, 0.0, 8L, "test", false));
        MethodHandle end = MethodHandles.dropArgumentsToMatch(target, 3, List.of(float.class), 1);
        System.out.println((long) end.invokeExact(2, 5L, "abc", 4f));
        MethodHandle constant = MethodHandles.dropArgumentsToMatch(
                MethodHandles.constant(int.class, 7), 0, List.of(String.class), 0);
        System.out.println((int) constant.invokeExact("x"));
        MethodHandle size = lookup.findStatic(DropArgumentsToMatchProbe.class, "size",
                MethodType.methodType(int.class, int[].class));
        System.out.println(MethodHandles.dropArgumentsToMatch(size, 0, List.of(int[].class), 0) == size);
        MethodHandle fixed = MethodHandles.dropArgumentsToMatch(size, 0, List.of(int.class, int[].class), 1);
        System.out.println(fixed.isVarargsCollector());
        System.out.println((int) fixed.invokeExact(8, new int[]{1, 2}));
        check(target, -1, List.of(), 0);
        check(target, 4, List.of(), 0);
        check(target, 1, List.of(long.class, String.class), -1);
        check(target, 1, List.of(long.class, String.class), 1);
        check(target, 1, List.of(long.class), 0);
        check(target, 1, List.of(long.class, Object.class), 0);
        check(target, 3, List.of(void.class), 0);
        check(target, 1, null, 0);
        check(null, 0, List.of(), 0);
    }
}
