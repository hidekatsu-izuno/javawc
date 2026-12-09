package sun.nio.fs;

import java.io.IOException;
import java.io.RandomAccessFile;
import jdk.internal.misc.Unsafe;
import javawc.internal.FileInputRuntime;
import javawc.internal.WasiFilePaths;

public class UnixBufferedCopyProbe {
    public static void exercise() throws IOException, UnixException {
        byte[] cwd = UnixNativeDispatcher.getcwd();
        check(cwd.length == 1 && cwd[0] == '/', "guest working directory");
        cwd[0] = '?';
        check(UnixNativeDispatcher.getcwd()[0] == '/', "fresh working directory bytes");
        exerciseDuplicateDescriptors();

        RandomAccessFile source = new RandomAccessFile("/data/source", 1);
        RandomAccessFile target = new RandomAccessFile("/data/target", 2);
        int src = source.getFD().descriptor();
        int dst = target.getFD().descriptor();
        Unsafe memory = new Unsafe();
        long buffer = memory.allocateMemory0(5);
        long cancel = memory.allocateMemory0(4);
        try {
            for (int i = 0; i < 4; i++) {
                memory.putByte(null, cancel + i, (byte) 0);
            }
            memory.putByte(null, cancel + 3, (byte) 1);
            expectErrno(dst, src, buffer, 5, cancel, 125);
            check(source.getFilePointer() == 5 && target.getFilePointer() == 0,
                    "cancel after read and before write");
            for (int i = 0; i < 5; i++) {
                check(memory.getByte(null, buffer + i) == '0' + i, "data in copy buffer");
            }

            UnixFileSystem.copy(dst, src, buffer, 5, 0L);
            check(source.getFilePointer() == 16 && target.getFilePointer() == 11,
                    "copy in full and partial chunks");
            UnixFileSystem.copy(dst, src, buffer, 5, cancel);
            check(source.getFilePointer() == 16 && target.getFilePointer() == 11,
                    "EOF with cancellation pending");
            expectErrno(dst, -1, buffer, 5, 0L, 9);
            expectErrno(dst, src, buffer, -1, 0L, 22);

            RandomAccessFile second = new RandomAccessFile("/data/source", 1);
            try {
                expectErrno(src, second.getFD().descriptor(), buffer, 5, 0L, 9);
                check(second.getFilePointer() == 5 && source.getFilePointer() == 16,
                        "write to read-only descriptor");
            } finally {
                second.getFD().close();
            }
        } finally {
            memory.freeMemory0(cancel);
            memory.freeMemory0(buffer);
            target.getFD().close();
            source.getFD().close();
        }
    }

    private static void exerciseDuplicateDescriptors() throws IOException, UnixException {
        int original = FileInputRuntime.open("/data/source");
        int first = UnixNativeDispatcher.dup(original);
        int second = UnixNativeDispatcher.dup(first);
        check(FileInputRuntime.read(original) == '0', "read original descriptor");
        check(FileInputRuntime.position(second) == 1, "duplicate sees the original position");
        UnixNativeDispatcher.close0(first);
        expectClosed(first);
        check(FileInputRuntime.read(second) == '1', "read duplicate descriptor");
        check(FileInputRuntime.position(original) == 2, "original sees the duplicate position");
        UnixNativeDispatcher.close0(original);
        expectClosed(original);
        check(FileInputRuntime.read(second) == '2', "duplicate survives the original close");
        UnixNativeDispatcher.close0(second);
        expectClosed(second);

        int directory = WasiFilePaths.open("/data", 2, 1);
        check(directory >= 0, "open directory descriptor");
        int alias = UnixNativeDispatcher.dup(directory);
        UnixNativeDispatcher.close0(directory);
        int child = WasiFilePaths.openRelative(alias, "source", 1, 0, 1);
        check(child >= 0 && FileInputRuntime.read(child) == '0', "relative open on directory alias");
        UnixNativeDispatcher.close0(alias);
        check(FileInputRuntime.read(child) == '1', "child survives directory close");
        UnixNativeDispatcher.close0(child);
        expectClosed(alias);
    }

    private static void expectClosed(int fd) throws IOException {
        try {
            UnixNativeDispatcher.dup(fd);
            throw new IOException("dup accepted a closed descriptor");
        } catch (UnixException e) {
            check(e.errno() == 9, "dup must report EBADF");
        }
        try {
            UnixNativeDispatcher.close0(fd);
            throw new IOException("close accepted a closed descriptor");
        } catch (UnixException e) {
            check(e.errno() == 9, "close must report EBADF");
        }
    }

    private static void expectErrno(int dst, int src, long buffer, int size, long cancel, int errno)
            throws IOException {
        try {
            UnixFileSystem.copy(dst, src, buffer, size, cancel);
        } catch (UnixException e) {
            check(e.errno() == errno, "expected errno " + errno + ", got " + e.errno());
            return;
        }
        throw new IOException("expected errno " + errno);
    }

    private static void check(boolean condition, String stage) throws IOException {
        if (!condition) {
            throw new IOException(stage);
        }
    }
}

class UnixFileSystem {
    private static native void bufferedCopy0(int dst, int src, long address, int size, long cancel)
            throws UnixException;

    static void copy(int dst, int src, long address, int size, long cancel) throws UnixException {
        bufferedCopy0(dst, src, address, size, cancel);
    }
}

class UnixNativeDispatcher {
    static native byte[] getcwd();
    static native int dup(int fd) throws UnixException;
    static native void close0(int fd) throws UnixException;
}

class UnixException extends Exception {
    private final int errno;

    UnixException(int errno) {
        this.errno = errno;
    }

    int errno() {
        return errno;
    }
}
