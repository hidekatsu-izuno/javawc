package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.io.RandomAccessFile;

public class FileLockProbe {
    private static final String PATH = "/data/locked";
    private static final int ACQUIRED = 0;
    private static final int BUSY = -1;

    private static final class Waiter extends Thread {
        private final FileDescriptor descriptor;
        boolean entered;
        int result = -99;

        Waiter(FileDescriptor descriptor) {
            this.descriptor = descriptor;
        }

        public void run() {
            entered = true;
            try {
                result = UnixFileDispatcherImpl.lock0(descriptor, true, 20, 4, false);
            } catch (IOException failure) {
                result = -98;
            }
        }
    }

    public static void exercise() throws IOException, InterruptedException {
        FileDescriptor owner = new RandomAccessFile(PATH, 2).getFD();
        FileDescriptor peer = new RandomAccessFile(PATH, 2).getFD();
        long mapping = -1;
        try {
            check(UnixFileDispatcherImpl.lock0(peer, false, 128, 1, false) == BUSY,
                    "host file lock");
            check(UnixFileDispatcherImpl.lock0(owner, false, 4, 8, true) == ACQUIRED,
                    "shared owner");
            check(UnixFileDispatcherImpl.lock0(peer, false, 4, 8, true) == ACQUIRED,
                    "shared peer");
            UnixFileDispatcherImpl.release0(peer, 4, 8);
            check(UnixFileDispatcherImpl.lock0(peer, false, 6, 1, false) == BUSY,
                    "overlapping exclusive lock");
            check(UnixFileDispatcherImpl.lock0(peer, false, 12, 3, false) == ACQUIRED,
                    "adjacent exclusive lock");
            UnixFileDispatcherImpl.release0(peer, 12, 3);
            UnixFileDispatcherImpl.release0(owner, 4, 8);
            check(UnixFileDispatcherImpl.lock0(peer, false, 6, 1, false) == ACQUIRED,
                    "previously locked range");
            UnixFileDispatcherImpl.release0(peer, 6, 1);

            check(UnixFileDispatcherImpl.lock0(owner, false, 256, Long.MAX_VALUE, false)
                    == ACQUIRED, "unbounded lock");
            check(UnixFileDispatcherImpl.lock0(peer, false, 1000000, 1, false) == BUSY,
                    "unbounded lock past EOF");
            UnixFileDispatcherImpl.release0(owner, 256, Long.MAX_VALUE);

            check(UnixFileDispatcherImpl.lock0(owner, false, 20, 4, false) == ACQUIRED,
                    "owner before blocking");
            Waiter waiter = new Waiter(peer);
            waiter.start();
            Thread.yield();
            check(waiter.entered && waiter.isAlive(), "blocking lock yields");
            UnixFileDispatcherImpl.release0(owner, 20, 4);
            waiter.join();
            check(waiter.result == ACQUIRED, "blocking lock acquires after release");
            UnixFileDispatcherImpl.release0(peer, 20, 4);

            check(UnixFileDispatcherImpl.lock0(owner, false, 20, 4, false) == ACQUIRED,
                    "owner before close during wait");
            FileDescriptor waiting = new RandomAccessFile(PATH, 2).getFD();
            Waiter pending = new Waiter(waiting);
            pending.start();
            Thread.yield();
            check(pending.entered && pending.isAlive(), "waiter before close");
            waiting.close();
            pending.join();
            check(pending.result == 2, "closing interrupts the pending lock");
            UnixFileDispatcherImpl.release0(owner, 20, 4);

            mapping = UnixFileDispatcherImpl.map0(owner, 0, 0, 4096, false);
            check(mapping > 0 && UnixFileDispatcherImpl.lock0(owner, false, 40, 8, false)
                    == ACQUIRED, "mapped lock owner");
            owner.close();
            check(UnixFileDispatcherImpl.lock0(peer, false, 40, 8, false) == ACQUIRED,
                    "close unlocks while mapping is live");
            UnixFileDispatcherImpl.release0(peer, 40, 8);

            FileDescriptor readOnly = new RandomAccessFile(PATH, 1).getFD();
            try {
                boolean denied = false;
                try {
                    UnixFileDispatcherImpl.lock0(readOnly, false, 20, 4, false);
                } catch (IOException expected) {
                    denied = true;
                }
                check(denied, "read-only descriptor cannot take exclusive lock");
            } finally {
                readOnly.close();
            }
        } finally {
            owner.close();
            peer.close();
            if (mapping > 0) UnixFileDispatcherImpl.unmap0(mapping, 4096);
        }
    }

    private static void check(boolean condition, String stage) throws IOException {
        if (!condition) {
            System.err.println(stage);
            throw new IOException(stage);
        }
    }
}

final class UnixFileDispatcherImpl {
    static native int lock0(FileDescriptor fd, boolean blocking, long start, long length,
                            boolean shared) throws IOException;
    static native void release0(FileDescriptor fd, long start, long length) throws IOException;
    static native long map0(FileDescriptor fd, int mode, long offset, long length, boolean sync)
            throws IOException;
    static native int unmap0(long address, long length);
}
