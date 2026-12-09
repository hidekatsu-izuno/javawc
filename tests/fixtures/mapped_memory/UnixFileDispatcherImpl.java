package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;
import jdk.internal.misc.Unsafe;

public class UnixFileDispatcherImpl {
    static native long allocationGranularity0();
    static native long map0(FileDescriptor fd, int mode, long offset, long length, boolean sync)
            throws IOException;
    static native int unmap0(long address, long length);
    static native long size0(FileDescriptor fd) throws IOException;
    static native int truncate0(FileDescriptor fd, long length) throws IOException;
    static native int read0(FileDescriptor fd, long address, int length) throws IOException;
    static native int pread0(FileDescriptor fd, long address, int length, long offset) throws IOException;
    static native long readv0(FileDescriptor fd, long address, int count) throws IOException;
    static native int write0(FileDescriptor fd, long address, int length) throws IOException;
    static native int pwrite0(FileDescriptor fd, long address, int length, long offset) throws IOException;
    static native long writev0(FileDescriptor fd, long address, int count) throws IOException;
    static native long seek0(FileDescriptor fd, long offset) throws IOException;
    static native int available0(FileDescriptor fd) throws IOException;
    static native int force0(FileDescriptor fd, boolean metadata) throws IOException;
    static native boolean isOther0(FileDescriptor fd) throws IOException;

    public long granularity() { return allocationGranularity0(); }
    public long map(FileDescriptor fd, int mode, long offset, long length) throws IOException {
        return map0(fd, mode, offset, length, false);
    }
    public int unmap(long address, long length) { return unmap0(address, length); }
    public long size(FileDescriptor fd) throws IOException { return size0(fd); }
    public int truncate(FileDescriptor fd, long length) throws IOException { return truncate0(fd, length); }

    public void exerciseChannel() throws IOException {
        String path = "/data/channel";
        RandomAccessFile stream = new RandomAccessFile(path, 6);
        FileDescriptor file = stream.getFD();
        Unsafe memory = new Unsafe();
        long large = memory.allocateMemory0(70_000);
        long bytes = memory.allocateMemory0(32);
        long vector = memory.allocateMemory0(32);
        try {
            put(memory, bytes, "abcdXEFGH");
            check(write0(file, bytes, 4) == 4 && stream.getFilePointer() == 4, "scalar write");
            check(pwrite0(file, bytes + 4, 1, 1) == 1 && seek0(file, -1) == 4, "positioned write");
            check(pread0(file, bytes + 16, 4, 0) == 4 && seek0(file, -1) == 4
                    && memory.getByte(null, bytes + 17) == 'X', "positioned read");

            iov(memory, vector, bytes + 5, 2, bytes + 7, 2);
            check(writev0(file, vector, 2) == 4 && stream.getFilePointer() == 8, "gather write");
            check(seek0(file, 5) == 5 && available0(file) == 3, "seek and available");
            iov(memory, vector, bytes + 21, 2, bytes + 23, 3);
            memory.putByte(null, bytes + 24, (byte) 99);
            check(readv0(file, vector, 2) == 3 && memory.getByte(null, bytes + 21) == 'F'
                    && memory.getByte(null, bytes + 22) == 'G'
                    && memory.getByte(null, bytes + 23) == 'H'
                    && memory.getByte(null, bytes + 24) == 99, "scatter short read");
            check(read0(file, bytes, 1) == -1 && pread0(file, bytes, 1, 8) == -1
                    && readv0(file, vector, 2) == -1, "EOF status");
            check(seek0(file, 0) == 0 && read0(file, bytes + 26, 2) == 2
                    && memory.getByte(null, bytes + 26) == 'a'
                    && memory.getByte(null, bytes + 27) == 'X', "scalar read");
            check(seek0(file, 99) == 99 && available0(file) == 0 && !isOther0(file), "metadata");
            memory.putByte(null, large + 69_999, (byte) 42);
            check(pwrite0(file, large, 70_000, 8) == 70_000 && size0(file) == 70_008
                    && pread0(file, bytes + 29, 1, 70_007) == 1
                    && memory.getByte(null, bytes + 29) == 42, "large transfer");
            check(force0(file, true) == 0 && force0(file, false) == 0
                    && truncate0(file, 6) == 0 && size0(file) == 6
                    && stream.getFilePointer() == 99, "sync and truncate");
            file.close();
            boolean closed = false;
            try { read0(file, bytes, 1); }
            catch (IOException expected) { closed = true; }
            check(closed, "closed descriptor");

            FileDescriptor appender = new FileOutputStream(path, true).getFD();
            try {
                put(memory, bytes, "QR");
                check(seek0(appender, 0) == 0, "append seek");
                check(pwrite0(appender, bytes, 1, 0) == 1 && seek0(appender, -1) == 0,
                        "positioned append");
                check(write0(appender, bytes + 1, 1) == 1 && seek0(appender, -1) == 8,
                        "sequential append");
            } finally {
                appender.close();
            }
        } finally {
            file.close();
            memory.freeMemory0(vector);
            memory.freeMemory0(bytes);
            memory.freeMemory0(large);
        }
    }

    private static void put(Unsafe memory, long address, String value) {
        for (int i = 0; i < value.length(); i++) {
            memory.putByte(null, address + i, (byte) value.charAt(i));
        }
    }

    private static void iov(Unsafe memory, long vector, long first, int firstSize, long second, int secondSize) {
        memory.putLong(null, vector, first);
        memory.putLong(null, vector + 8, firstSize);
        memory.putLong(null, vector + 16, second);
        memory.putLong(null, vector + 24, secondSize);
    }

    private static void check(boolean condition, String stage) throws IOException {
        if (!condition) {
            System.err.println(stage);
            throw new IOException(stage);
        }
    }
}
