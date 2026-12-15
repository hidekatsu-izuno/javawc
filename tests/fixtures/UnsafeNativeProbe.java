import java.lang.reflect.Field;
import sun.misc.Unsafe;

@SuppressWarnings("removal")
public class UnsafeNativeProbe {
    private static void check(boolean condition, String label) {
        if (!condition) throw new AssertionError(label);
    }

    private static void typed(Unsafe u, long p) {
        u.putByte(p, (byte) -41);
        u.putShort(p + 2, (short) -30000);
        u.putChar(p + 4, '\ufabc');
        u.putInt(p + 8, 0x87654321);
        u.putLong(p + 16, 0x123456789abcdefL);
        u.putFloat(p + 24, -2.75f);
        u.putDouble(p + 32, 4.125);
        check(u.getByte(null, p) == -41, "byte");
        check(u.getShort(null, p + 2) == -30000, "short");
        check(u.getChar(null, p + 4) == 0xfabc, "char");
        check(u.getInt(null, p + 8) == 0x87654321, "int");
        check(u.getLong(null, p + 16) == 0x123456789abcdefL, "long");
        check(u.getFloat(null, p + 24) == -2.75f, "float");
        check(u.getDouble(null, p + 32) == 4.125, "double");

        u.putByte(null, p, (byte) 99);
        u.putBoolean(null, p + 1, true);
        u.putShort(null, p + 2, (short) 1234);
        u.putChar(null, p + 4, 'A');
        u.putInt(null, p + 8, -67890);
        u.putLong(null, p + 16, -0x123456789L);
        u.putFloat(null, p + 24, 12.75f);
        u.putDouble(null, p + 32, -8.25);
        check(u.getByte(p) == 99 && u.getBoolean(null, p + 1), "null byte and boolean");
        check(u.getShort(p + 2) == 1234 && u.getChar(p + 4) == 'A', "null short and char");
        check(u.getInt(p + 8) == -67890 && u.getLong(p + 16) == -0x123456789L, "null int and long");
        check(u.getFloat(p + 24) == 12.75f && u.getDouble(p + 32) == -8.25, "null floating point");

        u.putAddress(p + 40, p + 8);
        long address = u.getAddress(p + 40);
        check(address == p + 8 && u.getInt(address) == -67890, "stored address");
        u.putAddress(p + 40, 0);
        check(u.getAddress(p + 40) == 0, "cleared address");
        u.putLong(p + 3, 0x0123456789abcdefL);
        check(u.getLong(p + 3) == 0x0123456789abcdefL, "unaligned long");
        u.putDouble(p + 1, -0.0);
        check(u.getLong(p + 1) == Long.MIN_VALUE, "signed zero");
        u.putInt(p + 5, 0x7fc01234);
        check(Float.floatToRawIntBits(u.getFloat(p + 5)) == 0x7fc01234, "NaN bits");
        u.putInt(null, p, 47);
        check(u.compareAndSwapInt(null, p, 47, 99), "native CAS");
        check(!u.compareAndSwapInt(null, p, 47, 1), "native CAS mismatch");
        check(u.getAndAddInt(null, p, -12) == 99 && u.getInt(p) == 87, "native addition");
        u.putLong(p, Long.MAX_VALUE);
        check(u.getAndSetLong(null, p, -1) == Long.MAX_VALUE && u.getLong(p) == -1, "native swap");
        System.out.println("typed access passed");
    }

    private static void copy(Unsafe u, long p) {
        u.setMemory(p, 64, (byte) 0x55);
        u.setMemory(null, p + 1, 7, (byte) -1);
        check(u.getByte(p) == 0x55 && u.getByte(p + 7) == -1 && u.getByte(p + 8) == 0x55, "fill range");

        long bytes = u.arrayBaseOffset(byte[].class);
        byte[] source = {0, 1, 2, 3, 4, 5, 6, 7};
        byte[] result = new byte[10];
        u.setMemory(result, bytes, result.length, (byte) -1);
        u.copyMemory(source, bytes, null, p, source.length);
        u.copyMemory(p, p + 2, 6);
        u.copyMemory(null, p, result, bytes + 1, 8);
        check(result[0] == -1 && result[9] == -1, "copy boundaries");
        for (int i = 0; i < 8; i++) {
            check(result[i + 1] == (i < 2 ? i : i - 2), "overlapping forward copy");
        }
        u.copyMemory(null, p + 2, null, p, 6);
        for (int i = 0; i < 6; i++) check(u.getByte(p + i) == i, "overlapping backward copy");

        long ints = u.arrayBaseOffset(int[].class);
        int[] words = {12, 0x12345678, -99, 34};
        int[] target = {13, 14, 15, 16};
        u.copyMemory(words, ints + 4, null, p + 16, 8);
        check(u.getInt(p + 16) == 0x12345678 && u.getInt(p + 20) == -99, "int array source");
        u.putInt(p + 20, 42);
        u.copyMemory(null, p + 16, target, ints + 4, 8);
        check(target[0] == 13 && target[1] == words[1] && target[2] == 42 && target[3] == 16, "int array target");
        u.setMemory(target, ints + 4, 4, (byte) 0x77);
        check(target[1] == 0x77777777 && target[2] == 42, "int array fill");
        u.copyMemory(words, ints, target, ints, 16);
        for (int i = 0; i < 4; i++) check(words[i] == target[i], "array copy");
        byte[] packed = new byte[16];
        u.putLong(packed, bytes + 3, 0x1122334455667788L);
        check(u.getInt(packed, bytes + 5) == 0x33445566, "unaligned byte array read");
        check(packed[3] == (byte) 0x88 && packed[10] == 0x11, "little-endian write");
        u.putInt(packed, bytes, 11);
        check(u.compareAndSwapInt(packed, bytes, 11, 15), "byte array CAS");
        int[] pair = {0,0};
        u.putShort(pair, ints + 3, (short) 0x1234);
        check(pair[0] == 0x34000000 && pair[1] == 0x12, "cross-element write");
        System.out.println("fill and copy passed");
    }

    public static void main(String[] args) throws Exception {
        Field field = Unsafe.class.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        Unsafe u = (Unsafe) field.get(null);
        check(u.allocateMemory(0) == 0, "empty allocation");
        u.freeMemory(0);

        long p = u.allocateMemory(64);
        try {
            check(p != 0, "allocate");
            typed(u, p);
            copy(u, p);
            u.putLong(p, 0x123456789L);
            u.putLong(p + 56, -1);
            u.setMemory(p, 0, (byte) 1);
            u.copyMemory(p + 56, p, 0);
            p = u.reallocateMemory(p, 128);
            check(p != 0 && u.getLong(p) == 0x123456789L && u.getLong(p + 56) == -1, "grow");
            u.putLong(p + 120, -2);
            check(u.getLong(p + 120) == -2, "new space");
            p = u.reallocateMemory(p, 16);
            check(p != 0 && u.getLong(p) == 0x123456789L, "shrink");
        } finally {
            u.freeMemory(p);
        }

        long q = u.reallocateMemory(0, 16);
        try {
            check(q != 0, "reallocate zero address");
            q = u.reallocateMemory(q, 0);
            check(q == 0, "reallocate zero length");
        } finally {
            if (q != 0) u.freeMemory(q);
        }
        System.out.println("allocation and resize passed");
    }
}
