import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.Arrays;

public class DropArgumentsProbe {
    public static int pair(int left, int right) { return left * 10 + right; }
    public static int size(int... values) { return values.length; }

    static void reject(MethodHandle target, int pos, Class<?>... types) {
        try {
            MethodHandles.dropArguments(target, pos, types);
            System.out.println("accepted");
        } catch (IllegalArgumentException | NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle pair = lookup.findStatic(DropArgumentsProbe.class, "pair",
                MethodType.methodType(int.class, int.class, int.class));
        Class<?>[] types = {long.class, String.class};
        MethodHandle middle = MethodHandles.dropArguments(pair, 1, types);
        types[0] = void.class;
        System.out.println((int) middle.invokeExact(4, 5L, (String) null, 2));
        MethodHandle bound = MethodHandles.insertArguments(middle, 0, 7);
        MethodHandle front = MethodHandles.dropArguments(bound, 0, Arrays.asList(Object.class, double.class));
        MethodHandle end = MethodHandles.dropArguments(front, 5, boolean.class);
        System.out.println((int) end.invokeExact((Object) null, 2.5, 3L, "x", 9, true));
        MethodHandle constant = MethodHandles.dropArguments(MethodHandles.constant(int.class, 12),
                0, int.class, long.class);
        System.out.println((int) constant.invokeExact(3, 4L));
        MethodHandle size = lookup.findStatic(DropArgumentsProbe.class, "size",
                MethodType.methodType(int.class, int[].class));
        System.out.println(MethodHandles.dropArguments(size, 0) == size);
        MethodHandle fixed = MethodHandles.dropArguments(size, 0, int.class);
        System.out.println(fixed.isVarargsCollector());
        System.out.println((int) fixed.invokeExact(0, new int[] {1, 2}));
        reject(pair, -1, String.class);
        reject(pair, 3);
        reject(pair, 1, void.class);
        reject(pair, 0, (Class<?>) null);
        reject(pair, 0, (Class<?>[]) null);
    }
}
