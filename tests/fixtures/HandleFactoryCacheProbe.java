import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.Arrays;

public class HandleFactoryCacheProbe {
    private static void check(Class<?> type, Object zero) throws Throwable {
        MethodHandle z = MethodHandles.zero(type);
        System.out.println(type.getName() + " zero " + (z == MethodHandles.zero(type))
                + " empty " + (z == MethodHandles.empty(z.type())));
        if (type == void.class) return;
        MethodHandle id = MethodHandles.identity(type);
        MethodHandle c = MethodHandles.constant(type, zero);
        Object value = id.invokeWithArguments(c.invokeWithArguments());
        if (type == char.class) value = (int) (Character) value;
        System.out.println("identity " + (id == MethodHandles.identity(type)) + " constant "
                + (c == z) + " value " + value);
    }

    public static void main(String[] args) throws Throwable {
        check(boolean.class, false);
        check(byte.class, (byte) 0);
        check(short.class, (byte) 0);
        check(char.class, (char) 0);
        check(int.class, 0);
        check(long.class, 0);
        check(float.class, 0f);
        check(double.class, 0d);
        check(void.class, null);
        check(Object.class, null);
        check(String.class, null);
        System.out.println(MethodHandles.constant(double.class, -0d).invokeWithArguments());
        System.out.println(MethodHandles.constant(int.class, 1).invokeWithArguments());
        for (int i = 0; i < 2; i++) {
            try {
                if (i == 0) MethodHandles.constant(void.class, null);
                else MethodHandles.identity(void.class);
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getMessage());
            }
        }
        MethodHandle id = MethodHandles.identity(int.class);
        MethodHandle discard = MethodHandles.empty(id.type());
        System.out.println((int) discard.invokeExact(7));
        System.out.println((int) MethodHandles.identity(int.class).invokeExact(7));
        MethodHandle length = MethodHandles.arrayLength(int[].class);
        MethodHandle blank = MethodHandles.empty(length.type());
        System.out.println((int) blank.invokeExact(new int[3]));
        System.out.println((int) MethodHandles.arrayLength(int[].class).invokeExact(new int[3]));
        MethodType limit = MethodType.genericMethodType(254);
        System.out.println(MethodHandles.empty(limit).type() == limit);
        Class<?>[] params = new Class<?>[128];
        Arrays.fill(params, long.class);
        for (Class<?> last : new Class<?>[]{int.class, long.class}) {
            params[127] = last;
            try {
                MethodType t = MethodType.methodType(int.class, params);
                System.out.println(MethodHandles.empty(t).type() == t);
            } catch (IllegalArgumentException ex) {
                System.out.println(ex.getMessage());
            }
        }
        HandleSlotProbe.main(args);
    }
}
