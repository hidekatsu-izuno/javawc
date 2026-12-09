package jdk.internal.misc;

public class NativeMemoryProbe {
    public static int exercise() {
        return new Unsafe().exercise();
    }
}

final class Unsafe {
    private native long allocateMemory0(long size);
    private native long reallocateMemory0(long address, long size);
    private native void freeMemory0(long address);
    private native void setMemory0(Object base, long address, long size, byte value);
    private native void copyMemory0(Object source, long src, Object target, long dst, long size);
    private native void copySwapMemory0(Object source, long src, Object target, long dst,
                                       long size, long width);

    native boolean getBoolean(Object base, long address);
    native byte getByte(Object base, long address);
    native short getShort(Object base, long address);
    native char getChar(Object base, long address);
    native int getInt(Object base, long address);
    native long getLong(Object base, long address);
    native float getFloat(Object base, long address);
    native double getDouble(Object base, long address);
    native void putBoolean(Object base, long address, boolean value);
    native void putByte(Object base, long address, byte value);
    native void putShort(Object base, long address, short value);
    native void putChar(Object base, long address, char value);
    native void putInt(Object base, long address, int value);
    native void putLong(Object base, long address, long value);
    native void putFloat(Object base, long address, float value);
    native void putDouble(Object base, long address, double value);
    native int getIntVolatile(Object base, long address);
    native long getLongVolatile(Object base, long address);
    native float getFloatVolatile(Object base, long address);
    native void putIntVolatile(Object base, long address, int value);
    native void putLongVolatile(Object base, long address, long value);
    native boolean compareAndSetInt(Object base, long address, int expected, int value);
    native int compareAndExchangeInt(Object base, long address, int expected, int value);
    native boolean compareAndSetLong(Object base, long address, long expected, long value);
    native long compareAndExchangeLong(Object base, long address, long expected, long value);
    private native long objectFieldOffset1(Class<?> owner, String name);
    private native int arrayBaseOffset0(Class<?> type);
    private native int arrayIndexScale0(Class<?> type);
    private native int getLoadAverage0(double[] sample, int count);

    static class Parent {
        private int count;
        private long total;
        static long shared;
    }
    static class Child extends Parent {}

    private int exerciseHeap() {
        Parent value = new Child();
        long count = objectFieldOffset1(Parent.class, "count");
        long total = objectFieldOffset1(Parent.class, "total");
        putIntVolatile(value, count, -2);
        putLong(value, total, Long.MIN_VALUE);
        if (value.count != -2 || getInt(value, count) != -2
                || getLongVolatile(value, total) != Long.MIN_VALUE) return 12;
        if (compareAndSetInt(value, count, 2, 3)
                || compareAndExchangeInt(value, count, 2, 4) != -2
                || value.count != -2) return 13;
        if (compareAndExchangeInt(value, count, -2, 7) != -2
                || !compareAndSetInt(value, count, 7, 9) || value.count != 9) return 14;
        if (compareAndSetLong(value, total, 0, 1)
                || compareAndExchangeLong(value, total, Long.MIN_VALUE, -5) != Long.MIN_VALUE
                || value.total != -5) return 15;
        long shared = objectFieldOffset1(Parent.class, "shared");
        putLongVolatile(Parent.class, shared, Long.MIN_VALUE);
        if (shared == total || compareAndExchangeLong(Parent.class, shared, Long.MIN_VALUE, 6)
                != Long.MIN_VALUE || Parent.shared != 6 || value.total != -5) return 26;
        try { getLong(Child.class, shared); return 27; }
        catch (IllegalArgumentException expected) {}

        int[] integers = new int[3];
        long at = arrayBaseOffset0(int[].class) + arrayIndexScale0(int[].class);
        putInt(integers, at, -100);
        if (!compareAndSetInt(integers, at, -100, 42)
                || getIntVolatile(integers, at) != 42 || integers[0] != 0 || integers[1] != 42)
            return 16;
        long[] longs = new long[2];
        at = arrayBaseOffset0(long[].class) + arrayIndexScale0(long[].class);
        putLongVolatile(longs, at, -1);
        if (!compareAndSetLong(longs, at, -1, 42) || longs[1] != 42) return 17;

        float[] floats = new float[1];
        at = arrayBaseOffset0(float[].class);
        putInt(floats, at, 0x80000000);
        if (compareAndSetInt(floats, at, 0, 0x3f800000)
                || compareAndExchangeInt(floats, at, 0x80000000, 0x3f800000) != 0x80000000
                || getFloatVolatile(floats, at) != 1.0f) return 18;
        double[] doubles = new double[1];
        at = arrayBaseOffset0(double[].class);
        putLong(doubles, at, 0x7ff8000000000042L);
        if (!compareAndSetLong(doubles, at, 0x7ff8000000000042L, 0x3ff0000000000000L)
                || doubles[0] != 1.0) return 19;
        byte[] bytes = new byte[2];
        at = arrayBaseOffset0(byte[].class);
        putByte(bytes, at + 1, (byte) 0x80);
        if (getByte(bytes, at + 1) != -128) return 20;
        try { compareAndSetInt(integers, 1, 0, 3); return 21; }
        catch (IllegalArgumentException expected) {}
        try { getIntVolatile(integers, 17179869184L); return 22; }
        catch (IllegalArgumentException expected) {}
        try { putLongVolatile(value, count, 0); return 23; }
        catch (IllegalArgumentException expected) {}
        return 42;
    }

    int exercise() {
        if (UnsafeConstants.ADDRESS_SIZE0 != 8 || UnsafeConstants.PAGE_SIZE != 4096
                || UnsafeConstants.BIG_ENDIAN || !UnsafeConstants.UNALIGNED_ACCESS
                || UnsafeConstants.DATA_CACHE_LINE_FLUSH_SIZE != 0) return 1;
        long address = allocateMemory0(32);
        long other = allocateMemory0(16);
        try {
            int heap = exerciseHeap();
            if (heap != 42) return heap;
            if (address == 0 || address % 8 != 0 || other == 0) return 2;
            putLong(null, address + 1, 0x01020304FFEEDDCCL);
            if (getInt(null, address + 1) != 0xFFEEDDCC
                    || getShort(null, address + 1) != (short) 0xDDCC
                    || getByte(null, address + 1) != (byte) 0xCC) return 3;
            putInt(null, address, 26);
            putShort(null, address + 4, (short) 0xFEED);
            putChar(null, address + 6, '\uFFFF');
            if (getLong(null, address) != 0xFFFFFEED0000001AL
                    || getChar(null, address + 6) != '\uFFFF') return 4;
            putDouble(null, address + 8, -72.25);
            putFloat(null, address + 16, -12.5f);
            putBoolean(null, address + 20, true);
            if (getDouble(null, address + 8) != -72.25
                    || getFloat(null, address + 16) != -12.5f
                    || getByte(null, address + 20) != 1) return 5;
            putByte(null, address + 20, (byte) -5);
            if (!getBoolean(null, address + 20)) return 6;
            setMemory0(null, other, 16, (byte) 0xFF);
            copySwapMemory0(null, address, null, other, 8, 8);
            if (getLong(null, other) != 0x1A000000EDFEFFFFL
                    || getLong(null, other + 8) != -1) return 7;
            copyMemory0(null, other, null, other + 2, 8);
            if (getLong(null, other + 2) != 0x1A000000EDFEFFFFL) return 8;
            long grown = reallocateMemory0(address, 128);
            if (grown == 0) return 9;
            address = grown;
            if (getFloat(null, address + 16) != -12.5f) return 10;
            if (reallocateMemory0(address, Long.MAX_VALUE) != 0
                    || getInt(null, address) != 26) return 11;
            putIntVolatile(null, other, -4);
            if (compareAndSetInt(null, other, 4, 7)
                    || compareAndExchangeInt(null, other, -4, Integer.MIN_VALUE) != -4
                    || getIntVolatile(null, other) != Integer.MIN_VALUE) return 24;
            putLongVolatile(null, other + 8, Long.MIN_VALUE);
            if (!compareAndSetLong(null, other + 8, Long.MIN_VALUE, -5)
                    || compareAndExchangeLong(null, other + 8, -4, 1) != -5
                    || getLongVolatile(null, other + 8) != -5) return 25;
            double[] load = {-1.0, -1.0, -1.0};
            if (getLoadAverage0(load, 0) != 0 || load[0] != -1.0) return 28;
            int samples = getLoadAverage0(load, 2);
            if (samples < -1 || samples > 2 || load[2] != -1.0) return 29;
            for (int i = 0; i < load.length; i++) {
                if (i < samples) {
                    if (!(load[i] >= 0.0)) return 30;
                } else if (load[i] != -1.0) return 31;
            }
            try { getLoadAverage0(new double[1], 2); return 32; }
            catch (ArrayIndexOutOfBoundsException expected) {}
            try { getLoadAverage0(null, 1); return 33; }
            catch (NullPointerException expected) {}
            return 42;
        } finally {
            freeMemory0(other);
            freeMemory0(address);
        }
    }
}

final class UnsafeConstants {
    static final int ADDRESS_SIZE0;
    static final int PAGE_SIZE;
    static final boolean BIG_ENDIAN;
    static final boolean UNALIGNED_ACCESS;
    static final int DATA_CACHE_LINE_FLUSH_SIZE;

    static {
        ADDRESS_SIZE0 = 0;
        PAGE_SIZE = 0;
        BIG_ENDIAN = false;
        UNALIGNED_ACCESS = false;
        DATA_CACHE_LINE_FLUSH_SIZE = 0;
    }
}
