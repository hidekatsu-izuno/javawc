package jdk.internal.misc;

public final class Unsafe {
    public native long allocateMemory0(long size);
    public native void freeMemory0(long address);
    public native byte getByte(Object base, long address);
    public native void putByte(Object base, long address, byte value);
    public native void putLong(Object base, long address, long value);
    public native void copyMemory0(Object source, long src, Object target, long dst, long length);
}
