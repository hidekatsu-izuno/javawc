package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;
import jdk.internal.misc.Unsafe;

public class DirectFileProbe {
    private static final String PATH = "/data/direct";

    public static void exercise() throws IOException {
        Unsafe memory = new Unsafe();
        RandomAccessFile file = new RandomAccessFile(PATH, 2);
        FileDescriptor fd = file.getFD();
        long raw = 0;
        long vector = 0;
        long mapping = 0;
        int block = 0;
        try {
            block = UnixFileDispatcherImpl.setDirect0(fd);
            check(block > 1 && (block & (block - 1)) == 0, "direct block alignment");
            raw = memory.allocateMemory0(3L * block);
            vector = memory.allocateMemory0(32);
            long first = (raw + block - 1) & -(long) block;
            long second = first + block;
            check(UnixFileDispatcherImpl.setDirect0(fd) == block, "repeated enable");
            FileDescriptor competitor = new RandomAccessFile(PATH, 2).getFD();
            try {
                check(UnixFileDispatcherImpl.lock0(fd, false, 0, block, false) == 0
                        && UnixFileDispatcherImpl.lock0(competitor, false, 0, block, false) == -1,
                        "direct channel retains its file locks");
                UnixFileDispatcherImpl.release0(fd, 0, block);
            } finally {
                competitor.close();
            }
            memory.putByte(null, first, (byte) 'a');
            check(UnixFileDispatcherImpl.write0(fd, first, block) == block
                    && file.getFilePointer() == block, "scalar write");

            memory.putByte(null, first, (byte) 'd');
            check(UnixFileDispatcherImpl.pwrite0(fd, first, block, 3L * block) == block
                    && file.getFilePointer() == block, "positioned write");
            memory.putByte(null, first, (byte) 'b');
            memory.putByte(null, second, (byte) 'c');
            writeIovec(memory, vector, first, second, block, block);
            check(UnixFileDispatcherImpl.writev0(fd, vector, 2) == 2L * block
                    && file.getFilePointer() == 3L * block, "gather write");

            check(UnixFileDispatcherImpl.pread0(fd, first, block, 3L * block) == block
                    && memory.getByte(null, first) == 'd' && file.getFilePointer() == 3L * block,
                    "positioned read");
            check(UnixFileDispatcherImpl.seek0(fd, 0) == 0
                    && UnixFileDispatcherImpl.readv0(fd, vector, 2) == 2L * block
                    && memory.getByte(null, first) == 'a' && memory.getByte(null, second) == 'b'
                    && file.getFilePointer() == 2L * block, "scatter read");
            check(UnixFileDispatcherImpl.read0(fd, first, block) == block
                    && memory.getByte(null, first) == 'c', "scalar read");
            check(UnixFileDispatcherImpl.pread0(fd, first, block, 4L * block) == -1, "EOF");

            boolean rejected = false;
            try { UnixFileDispatcherImpl.pread0(fd, first + 1, block, 0); }
            catch (IOException expected) { rejected = true; }
            check(rejected, "unaligned native address");
            rejected = false;
            try { UnixFileDispatcherImpl.pwrite0(fd, first, block, 1); }
            catch (IOException expected) { rejected = true; }
            check(rejected, "unaligned file position");
            writeIovec(memory, vector, first, second, block, block - 1);
            rejected = false;
            try { UnixFileDispatcherImpl.readv0(fd, vector, 2); }
            catch (IOException expected) { rejected = true; }
            check(rejected && file.getFilePointer() == 3L * block, "unaligned vector entry");

            mapping = UnixFileDispatcherImpl.map0(fd, 0, 0, block, false);
            fd.close();
            check(memory.getByte(null, mapping) == 'a', "mapping retains buffered access");
            FileDescriptor reopened = new RandomAccessFile(PATH, 1).getFD();
            try {
                check(UnixFileDispatcherImpl.read0(reopened, first, 1) == 1
                        && memory.getByte(null, first) == 'a', "buffered reopen");
            } finally {
                reopened.close();
            }

            FileDescriptor append = new FileOutputStream(PATH, true).getFD();
            try {
                check(UnixFileDispatcherImpl.setDirect0(append) == block, "enable append");
                memory.putByte(null, first, (byte) 'e');
                check(UnixFileDispatcherImpl.pwrite0(append, first, block, 0) == block
                        && UnixFileDispatcherImpl.seek0(append, -1) == 0, "positioned append");
                memory.putByte(null, first, (byte) 'f');
                check(UnixFileDispatcherImpl.write0(append, first, block) == block
                        && UnixFileDispatcherImpl.seek0(append, -1) == 6L * block, "direct append");
            } finally {
                append.close();
            }
        } finally {
            fd.close();
            if (mapping > 0) UnixFileDispatcherImpl.unmap0(mapping, block);
            if (vector > 0) memory.freeMemory0(vector);
            if (raw > 0) memory.freeMemory0(raw);
        }
    }

    private static void writeIovec(Unsafe memory, long vector, long first, long second, int left, int right) {
        memory.putLong(null, vector, first);
        memory.putLong(null, vector + 8, left);
        memory.putLong(null, vector + 16, second);
        memory.putLong(null, vector + 24, right);
    }

    private static void check(boolean condition, String stage) throws IOException {
        if (!condition) {
            System.err.println(stage);
            throw new IOException(stage);
        }
    }
}

final class UnixFileDispatcherImpl {
    static native int setDirect0(FileDescriptor fd) throws IOException;
    static native long seek0(FileDescriptor fd, long offset) throws IOException;
    static native int read0(FileDescriptor fd, long address, int length) throws IOException;
    static native int pread0(FileDescriptor fd, long address, int length, long offset) throws IOException;
    static native long readv0(FileDescriptor fd, long iovec, int count) throws IOException;
    static native int write0(FileDescriptor fd, long address, int length) throws IOException;
    static native int pwrite0(FileDescriptor fd, long address, int length, long offset) throws IOException;
    static native long writev0(FileDescriptor fd, long iovec, int count) throws IOException;
    static native long map0(FileDescriptor fd, int mode, long offset, long length, boolean sync) throws IOException;
    static native int unmap0(long address, long length);
    static native int lock0(FileDescriptor fd, boolean blocking, long start, long length,
                            boolean shared) throws IOException;
    static native void release0(FileDescriptor fd, long start, long length) throws IOException;
}
