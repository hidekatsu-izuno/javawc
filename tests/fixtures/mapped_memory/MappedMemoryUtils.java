package java.nio;

import java.io.FileDescriptor;
import java.io.IOException;
import java.io.RandomAccessFile;
import jdk.internal.misc.Unsafe;
import sun.nio.ch.UnixFileDispatcherImpl;

public class MappedMemoryUtils {
    private static native void registerNatives();
    private static native boolean isLoaded0(long address, long length, long pages);
    private static native void load0(long address, long length);
    private static native void unload0(long address, long length);
    private static native void force0(FileDescriptor fd, long address, long length) throws IOException;
    static { registerNatives(); }

    public static void exercise() throws IOException {
        UnixFileDispatcherImpl dispatcher = new UnixFileDispatcherImpl();
        dispatcher.exerciseChannel();
        long page = dispatcher.granularity();
        String path = "/data/mapped";
        FileDescriptor rw = new RandomAccessFile(path, 2).getFD();
        if (dispatcher.size(rw) != 1) throw new IOException("initial file size");
        if (dispatcher.truncate(rw, page * 2 + 33) != 0)
            throw new IOException("resize");
        long shared = dispatcher.map(rw, 1, page, page + 33);
        long privateMap = dispatcher.map(rw, 2, page, page + 33);
        if (shared % page != 0 || privateMap % page != 0) throw new IOException("alignment");
        rw.close();

        FileDescriptor ro = new RandomAccessFile(path, 1).getFD();
        long reader = dispatcher.map(ro, 0, page, page + 33);
        boolean denied = false;
        try {
            dispatcher.map(ro, 1, page, 1);
        } catch (IOException expected) {
            denied = true;
        }
        if (!denied) throw new IOException("accepted a write mapping for a read-only descriptor");
        ro.close();

        Unsafe access = new Unsafe();
        load0(shared, page + 33);
        isLoaded0(shared, page + 33, 2);
        access.putByte(null, shared + 5, (byte) 's');
        if (access.getByte(null, reader + 5) != 's') throw new IOException("shared file contents");
        access.putByte(null, privateMap + 5, (byte) 'p');
        access.putByte(null, shared + 6, (byte) 't');
        if (access.getByte(null, privateMap + 5) != 'p'
                || access.getByte(null, privateMap + 6) != 0
                || access.getByte(null, shared + 5) != 's')
            throw new IOException("private page isolation");
        access.copyMemory0(null, shared + 5, null, shared + page + 7, 2);
        force0(rw, privateMap, page + 33);
        force0(rw, shared + page, 9);
        unload0(shared, page + 33);
        if (access.getByte(null, shared + page + 8) != 't')
            throw new IOException("contents after unload");
        if (dispatcher.unmap(privateMap, page + 33) != 0
                || dispatcher.unmap(reader, page + 33) != 0
                || dispatcher.unmap(shared, page + 33) != 0
                || dispatcher.unmap(shared, page + 33) == 0)
            throw new IOException("unmap status");
    }
}
