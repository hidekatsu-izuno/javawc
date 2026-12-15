import java.lang.reflect.Field;
import sun.misc.Unsafe;

@SuppressWarnings("removal")
public class UnsafeArraysProbe {
    private static void check(boolean result, String operation) {
        if (!result) throw new AssertionError(operation);
    }

    private static long middle(Unsafe u, Class<?> type) {
        int base = u.arrayBaseOffset(type);
        int scale = u.arrayIndexScale(type);
        System.out.println(type.getName() + " " + base + " " + scale);
        return (long) base + scale;
    }

    private static void testBoolean(Unsafe u) {
        boolean left = true, right = false;
        boolean[] a = {left, right, left};
        long offset = middle(u, boolean[].class);
        u.putBoolean(a, offset, true);
        check(a[1] == true && u.getBooleanVolatile(a, offset) == true, "boolean plain write");
        u.putBooleanVolatile(a, offset, false);
        check(a[1] == false && u.getBoolean(a, offset) == false, "boolean volatile write");
        check(a[0] == left && a[2] == left, "boolean neighbors");
    }

    private static void testByte(Unsafe u) {
        byte left = (byte) 12, right = (byte) -100;
        byte[] a = {left, right, left};
        long offset = middle(u, byte[].class);
        u.putByte(a, offset, (byte) -78);
        check(a[1] == (byte) -78 && u.getByteVolatile(a, offset) == (byte) -78, "byte plain write");
        u.putByteVolatile(a, offset, (byte) 56);
        check(a[1] == (byte) 56 && u.getByte(a, offset) == (byte) 56, "byte volatile write");
        check(a[0] == left && a[2] == left, "byte neighbors");
    }

    private static void testShort(Unsafe u) {
        short left = (short) 12, right = (short) -32000;
        short[] a = {left, right, left};
        long offset = middle(u, short[].class);
        u.putShort(a, offset, (short) -4078);
        check(a[1] == (short) -4078 && u.getShortVolatile(a, offset) == (short) -4078, "short plain write");
        u.putShortVolatile(a, offset, (short) 5656);
        check(a[1] == (short) 5656 && u.getShort(a, offset) == (short) 5656, "short volatile write");
        check(a[0] == left && a[2] == left, "short neighbors");
    }

    private static void testChar(Unsafe u) {
        char left = 'a', right = '\ufedc';
        char[] a = {left, right, left};
        long offset = middle(u, char[].class);
        u.putChar(a, offset, '\uabcd');
        check(a[1] == '\uabcd' && u.getCharVolatile(a, offset) == '\uabcd', "char plain write");
        u.putCharVolatile(a, offset, '\ueeee');
        check(a[1] == '\ueeee' && u.getChar(a, offset) == '\ueeee', "char volatile write");
        check(a[0] == left && a[2] == left, "char neighbors");
    }

    private static void testFloat(Unsafe u) {
        float left = 1.25f, right = -2.5f;
        float[] a = {left, right, left};
        long offset = middle(u, float[].class);
        u.putFloat(a, offset, 3.75f);
        check(a[1] == 3.75f && u.getFloatVolatile(a, offset) == 3.75f, "float plain write");
        u.putFloatVolatile(a, offset, -4.5f);
        check(a[1] == -4.5f && u.getFloat(a, offset) == -4.5f, "float volatile write");
        check(a[0] == left && a[2] == left, "float neighbors");
    }

    private static void testDouble(Unsafe u) {
        double left = 1.25, right = -2.5;
        double[] a = {left, right, left};
        long offset = middle(u, double[].class);
        u.putDouble(a, offset, 3.75);
        check(a[1] == 3.75 && u.getDoubleVolatile(a, offset) == 3.75, "double plain write");
        u.putDoubleVolatile(a, offset, -4.5);
        check(a[1] == -4.5 && u.getDouble(a, offset) == -4.5, "double volatile write");
        check(a[0] == left && a[2] == left, "double neighbors");
    }

    private static void testInt(Unsafe u) {
        int left = 1, right = -2;
        int[] a = {left, right, left};
        long offset = middle(u, int[].class);
        u.putInt(a, offset, 0x70123456);
        check(a[1] == 0x70123456 && u.getIntVolatile(a, offset) == 0x70123456, "int plain write");
        u.putIntVolatile(a, offset, -4000);
        check(a[1] == -4000 && u.getInt(a, offset) == -4000, "int volatile write");
        u.putOrderedInt(a, offset, 7);
        check(!u.compareAndSwapInt(a, offset, 8, 9) && a[1] == 7, "int CAS miss");
        check(u.compareAndSwapInt(a, offset, 7, Integer.MAX_VALUE), "int CAS hit");
        check(u.getAndAddInt(a, offset, 1) == Integer.MAX_VALUE, "int add");
        check(u.getAndSetInt(a, offset, -42) == Integer.MIN_VALUE && a[1] == -42, "int set");
        check(a[0] == left && a[2] == left, "int neighbors");
    }

    private static void testLong(Unsafe u) {
        long left = 1L, right = -200L;
        long[] a = {left, right, left};
        long offset = middle(u, long[].class);
        u.putLong(a, offset, 0x70123456789abcdL);
        check(a[1] == 0x70123456789abcdL && u.getLongVolatile(a, offset) == 0x70123456789abcdL, "long plain write");
        u.putLongVolatile(a, offset, -4000L);
        check(a[1] == -4000L && u.getLong(a, offset) == -4000L, "long volatile write");
        u.putOrderedLong(a, offset, 7L);
        check(!u.compareAndSwapLong(a, offset, 8L, 9L) && a[1] == 7L, "long CAS miss");
        check(u.compareAndSwapLong(a, offset, 7L, Long.MAX_VALUE), "long CAS hit");
        check(u.getAndAddLong(a, offset, 1L) == Long.MAX_VALUE, "long add");
        check(u.getAndSetLong(a, offset, -42L) == Long.MIN_VALUE && a[1] == -42L, "long set");
        check(a[0] == left && a[2] == left, "long neighbors");
    }

    private static void testObject(Unsafe u) {
        Object left = new Object(), right = new Object();
        Object[] a = {left, right, left};
        long offset = middle(u, Object[].class);
        u.putObject(a, offset, "first");
        check(a[1] == "first" && u.getObjectVolatile(a, offset) == "first", "Object plain write");
        u.putObjectVolatile(a, offset, "second");
        check(a[1] == "second" && u.getObject(a, offset) == "second", "Object volatile write");
        Object expected = new String("same");
        Object equal = new String("same");
        u.putOrderedObject(a, offset, expected);
        check(!u.compareAndSwapObject(a, offset, equal, null) && a[1] == expected, "object CAS identity");
        check(u.compareAndSwapObject(a, offset, expected, null), "object CAS hit");
        check(u.getAndSetObject(a, offset, equal) == null && a[1] == equal, "object set");
        check(a[0] == left && a[2] == left, "Object neighbors");
    }

    public static void main(String[] args) throws Exception {
        Field field = Unsafe.class.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        Unsafe u = (Unsafe) field.get(null);
        check(u != null && u == field.get(null), "theUnsafe identity");
        System.out.println("sizes " + u.addressSize() + " " + u.pageSize());
        testBoolean(u);
        testByte(u);
        testShort(u);
        testChar(u);
        testFloat(u);
        testDouble(u);
        testInt(u);
        testLong(u);
        testObject(u);
        u.loadFence();
        u.storeFence();
        u.fullFence();

        Exception expected = new Exception("marker");
        try {
            u.throwException(expected);
            throw new AssertionError("throwException returned");
        } catch (Exception actual) {
            check(expected == actual, "throwException identity");
        }
        System.out.println("array operations passed");
    }
}
