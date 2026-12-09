package java.util.zip;

import jdk.internal.misc.Unsafe;

public final class ChecksumProbe {
    public static void verify() {
        byte[] data = new byte[131137];
        for (int index = 0; index < data.length; index++) {
            data[index] = (byte) (index * 29 + index / 251);
        }
        byte[] digits = {49, 50, 51, 52, 53, 54, 55, 56, 57};
        Unsafe memory = new Unsafe();
        long base = memory.allocateMemory0(16);
        try {
            memory.putLong(null, base + 1, 0x3837363534333231L);
            memory.putByte(null, base + 9, (byte) 57);
            Adler32.verify(digits, data, base);
            CRC32.verify(digits, data, base);
        } finally {
            memory.freeMemory0(base);
        }
    }
}

final class Adler32 {
    private static native int update(int adler, int value);
    private static native int updateBytes(int adler, byte[] input, int offset, int length);
    private static native int updateByteBuffer(int adler, long address, int offset, int length);

    static void verify(byte[] digits, byte[] data, long address) {
        int state = 1;
        for (byte digit : digits) state = update(state, digit | 0x100);
        if (state != 0x091e01de || updateBytes(1, digits, 0, 9) != state
                || updateByteBuffer(1, address, 1, 9) != state)
            throw new RuntimeException("Adler-32 input forms");
        if (updateBytes(1, data, 31, data.length - 31) != 0x54e51082
                || updateBytes(state, data, data.length, 0) != state)
            throw new RuntimeException("Adler-32 array bounds or chunking");
        boolean rejected = false;
        try {
            updateBytes(state, data, 2147483647, 1);
        } catch (ArrayIndexOutOfBoundsException expected) {
            rejected = true;
        }
        if (!rejected) throw new RuntimeException("Adler-32 unchecked index");
    }
}

final class CRC32 {
    private static native int update(int crc, int value);
    private static native int updateBytes0(int crc, byte[] input, int offset, int length);
    private static native int updateByteBuffer0(int crc, long address, int offset, int length);

    static void verify(byte[] digits, byte[] data, long address) {
        int state = 0;
        for (byte digit : digits) state = update(state, digit | 0x100);
        if (state != 0xcbf43926 || updateBytes0(0, digits, 0, 9) != state
                || updateByteBuffer0(0, address, 1, 9) != state)
            throw new RuntimeException("CRC-32 input forms");
        int prefix = updateBytes0(0, data, 31, 40000);
        if (updateBytes0(prefix, data, 40031, data.length - 40031) != 0xa7a1a905
                || updateBytes0(state, data, data.length, 0) != state)
            throw new RuntimeException("CRC-32 state across chunks");
        boolean rejected = false;
        try {
            updateBytes0(state, null, 0, 1);
        } catch (NullPointerException expected) {
            rejected = true;
        }
        if (!rejected) throw new RuntimeException("CRC-32 unchecked null");
    }
}
