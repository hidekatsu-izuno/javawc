import java.lang.reflect.Method;
import java.util.concurrent.Callable;

public class IntegerWrapperProbe {
    private static void check(Callable<?> operation) throws Exception {
        try {
            System.out.println(operation.call());
        } catch (IllegalArgumentException | ArithmeticException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        long[] values = {0, 1, Long.MAX_VALUE, Long.MIN_VALUE, -1};
        StringBuilder signs = new StringBuilder();
        for (long left : values) {
            for (long right : values) {
                signs.append(Long.compareUnsigned(left, right)).append(',');
            }
        }
        System.out.println(signs);
        System.out.println(Integer.compareUnsigned(-1, 0) + ":" + Integer.compareUnsigned(Integer.MIN_VALUE, -1));
        System.out.println(Byte.toUnsignedInt((byte) -7) + ":" + Byte.toUnsignedLong((byte) -1));
        System.out.println(Short.toUnsignedInt((short) -1) + ":" + Short.toUnsignedLong(Short.MIN_VALUE));
        System.out.println(Integer.toUnsignedLong(-1));
        System.out.println(Integer.divideUnsigned(-1, 3) + ":" + Integer.remainderUnsigned(-1, 3));
        System.out.println(Long.divideUnsigned(-1, 7) + ":" + Long.remainderUnsigned(-1, 7));
        System.out.println(Long.divideUnsigned(-1, Long.MIN_VALUE) + ":" + Long.remainderUnsigned(-1, Long.MIN_VALUE));
        check(() -> Integer.divideUnsigned(-1, 0));
        check(() -> Long.divideUnsigned(-1, 0));
        check(() -> Long.divideUnsigned(1, 0));
        check(() -> Long.divideUnsigned(0, 0));
        check(() -> Long.remainderUnsigned(1, 0));
        try {
            Method bytes = Byte.class.getMethod("compareUnsigned", byte.class, byte.class);
            Method shorts = Short.class.getMethod("compareUnsigned", short.class, short.class);
            System.out.println(bytes.invoke(null, (byte) -1, (byte) 0) + ":" + shorts.invoke(null, (short) 1, (short) -1));
        } catch (NoSuchMethodException absent) {
            System.out.println("narrow compare absent");
        }
        System.out.println(Long.class.getMethod("compareUnsigned", long.class, long.class).invoke(null, -1L, 7L));

        check(() -> Byte.parseByte("-128"));
        check(() -> Byte.parseByte("+7f", 16));
        check(() -> Byte.parseByte("128"));
        check(() -> Byte.parseByte("-81", 16));
        check(() -> Short.parseShort("-32768"));
        check(() -> Short.parseShort("7FFF", 16));
        check(() -> Short.parseShort("8000", 16));
        check(() -> Short.parseShort("١٢٣"));
        check(() -> Short.parseShort("2147483648"));
        check(() -> Short.parseShort(null));
        check(() -> Short.parseShort("5", 1));
        System.out.println((Byte.valueOf("127") == Byte.valueOf((byte) 127)) + ":" + Short.valueOf("a", 16));
        System.out.println(Short.class.getMethod("parseShort", String.class).invoke(null, "765"));
        System.out.println(Short.class.getConstructor(String.class).newInstance("-999"));
    }
}
