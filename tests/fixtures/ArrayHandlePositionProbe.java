import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class ArrayHandlePositionProbe {
    public static String format(String head, long[] values, int tail) {
        long result = 0;
        for (long value : values) result = 10 * result + value;
        return head + result + ":" + tail;
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle format = MethodHandles.lookup().findStatic(ArrayHandlePositionProbe.class,
                "format", MethodType.methodType(String.class, String.class, long[].class, int.class));
        MethodHandle collect = format.asCollector(1, long[].class, 2);
        System.out.println((String) collect.invokeExact("first", 3L, 5L, 8));
        MethodHandle spread = collect.asSpreader(1, int[].class, 2);
        System.out.println((String) spread.invokeExact("second", new int[]{4,2}, 7));
        MethodHandle bind = spread.bindTo("bound");
        System.out.println((String) bind.invokeExact(new int[]{7, 9}, 3));
        MethodHandle zero = format.asCollector(1, long[].class, 0);
        System.out.println((String) zero.invokeExact("empty", 9));
        MethodHandle zeroSpread = zero.asSpreader(0, Object[].class, 0);
        System.out.println((String) zeroSpread.invokeExact((Object[]) null, "start", 8));
        try {
            collect.asSpreader(3, int[].class, 2);
        } catch (IllegalArgumentException expected) { System.out.println("past end"); }
        try {
            format.asCollector(-1, long[].class, 0);
        } catch (IllegalArgumentException expected) { System.out.println("negative"); }
    }
}
