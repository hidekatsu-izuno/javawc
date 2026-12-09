package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import jdk.internal.misc.Unsafe;

public class PipeProbe {
    private static final int EOF = -1;
    private static final int UNAVAILABLE = -2;
    private static final int INTERRUPTED = -3;

    public static int exercise() throws IOException, InterruptedException {
        Unsafe memory = new Unsafe();
        long data = memory.allocateMemory0(65536);
        long vectors = memory.allocateMemory0(32);
        long event = memory.allocateMemory0(EPoll.size());
        try {
            exerciseNonblocking(memory, data, vectors, event);
            exercisePoll(memory, vectors);
            exerciseBlocking(data);
            exerciseNativeSignals(memory, data);
            return 42;
        } finally {
            memory.freeMemory0(event);
            memory.freeMemory0(vectors);
            memory.freeMemory0(data);
        }
    }

    private static void exercisePoll(Unsafe memory, long records) throws IOException {
        long descriptors = IOUtil.makePipe(false);
        FileDescriptor reader = IOUtil.descriptor((int) (descriptors >>> 32));
        FileDescriptor writer = IOUtil.descriptor((int) descriptors);
        int input = IOUtil.fdVal(reader);
        int output = IOUtil.fdVal(writer);
        try {
            pollEntry(memory, records, input, 1);
            pollEntry(memory, records + 8, output, 4);
            pollEntry(memory, records + 16, -1, 1);
            pollEntry(memory, records + 24, 123, 1);
            check(PollSelectorImpl.poll(records, 4, 0) == 2
                && memory.getShort(null, records + 6) == 0
                && memory.getShort(null, records + 14) == 4
                && memory.getShort(null, records + 22) == 0
                && memory.getShort(null, records + 30) == 32, "pollfd masks for empty, writable, ignored, and invalid entries");

            pollEntry(memory, records + 24, input, 4);
            check(IOUtil.write1(output, (byte) 42) == 1 && PollSelectorImpl.poll(records, 4, 100) == 2
                && memory.getShort(null, records + 6) == 1
                && memory.getShort(null, records + 30) == 0, "pollfd keeps separate masks for duplicate descriptors");
            check(IOUtil.drain(input) && PollSelectorImpl.poll(records, 1, 1) == 0
                && memory.getShort(null, records + 6) == 0, "pollfd timeout clears stale readiness");
        } finally {
            UnixDispatcher.close(writer);
            UnixDispatcher.close(reader);
        }
    }

    private static void pollEntry(Unsafe memory, long address, int fd, int events) {
        memory.putInt(null, address, fd);
        memory.putShort(null, address + 4L, (short) events);
        memory.putShort(null, address + 6L, (short) -1);
    }

    private static void exerciseNonblocking(Unsafe memory, long data, long vectors, long event)
            throws IOException {
        long descriptors = IOUtil.makePipe(false);
        FileDescriptor reader = IOUtil.descriptor((int) (descriptors >>> 32));
        FileDescriptor writer = IOUtil.descriptor((int) descriptors);
        int input = IOUtil.fdVal(reader);
        int output = IOUtil.fdVal(writer);
        int selector = EPoll.create();
        try {
            check(SocketDispatcher.read(reader, data, 1) == UNAVAILABLE
                    && IOUtil.drain1(input) == 0 && !IOUtil.drain(input), "empty pipe");
            check(EPoll.ctl(selector, 1, input, 1) == 0
                    && EPoll.wait(selector, event, 1, 0) == 0, "empty pipe readiness");
            check(IOUtil.write1(output, (byte) 'a') == 1
                    && EPoll.wait(selector, event, 1, 0) == 1
                    && EPoll.flags(memory, event) == 1, "ready readable pipe");
            check(SocketDispatcher.read(reader, data, 1) == 1
                    && memory.getByte(null, data) == 'a', "byte write and read");

            memory.putByte(null, data, (byte) 'b');
            memory.putByte(null, data + 7, (byte) 'c');
            vector(memory, vectors, data, data + 7);
            check(SocketDispatcher.writev(writer, vectors, 2) == 2, "gather write");
            vector(memory, vectors, data + 13, data + 17);
            check(SocketDispatcher.readv(reader, vectors, 2) == 2
                    && memory.getByte(null, data + 13) == 'b'
                    && memory.getByte(null, data + 17) == 'c', "scatter read");

            check(SocketDispatcher.write(writer, data, 65536) == 65536
                    && IOUtil.write1(output, (byte) 0) == UNAVAILABLE, "pipe backpressure");
            check(IOUtil.drain1(input) == 1 && SocketDispatcher.write(writer, data, 2) == UNAVAILABLE,
                    "atomic short pipe write");
            UnixDispatcher.close(writer);
            check(EPoll.wait(selector, event, 1, 0) == 1 && EPoll.flags(memory, event) == 17,
                    "pipe hangup with pending bytes");
            check(IOUtil.drain(input) && SocketDispatcher.read(reader, data, 1) == EOF
                    && IOUtil.drain1(input) == 0, "read end of closed pipe");
            check(EPoll.wait(selector, event, 1, 0) == 1 && EPoll.flags(memory, event) == 16,
                    "pipe hangup after drain");
        } finally {
            UnixDispatcher.close(writer);
            UnixDispatcher.close(reader);
            UnixFileDispatcherImpl.closeIntFD(selector);
        }
    }

    private static final class Reader extends Thread {
        private final FileDescriptor fd;
        private final long address;
        boolean entered;
        int received;
        long token;

        Reader(FileDescriptor fd, long address) {
            this.fd = fd;
            this.address = address;
        }

        public void run() {
            token = NativeThread.current();
            entered = true;
            try {
                received = SocketDispatcher.read(fd, address, 8);
            } catch (IOException failure) {
                received = -99;
            }
        }
    }

    private static final class MonitorWaiter extends Thread {
        long token;
        boolean ready;

        public synchronized void run() {
            token = NativeThread.current();
            try {
                while (!ready) wait();
            } catch (InterruptedException error) {
                throw new AssertionError("NIO signal interrupted a monitor wait");
            }
        }

        synchronized void release() {
            ready = true;
            notify();
        }
    }

    private static final class Signaler extends Thread {
        final long target;
        final int writer;

        Signaler(long target, int writer) {
            this.target = target;
            this.writer = writer;
        }

        public void run() {
            NativeThread.signal(target);
            Thread.yield();
            try {
                IOUtil.write1(writer, (byte) 42);
            } catch (IOException error) {
                throw new AssertionError("NIO signal wakeup write failed");
            }
        }
    }

    private static void exerciseNativeSignals(Unsafe memory, long data) throws IOException, InterruptedException {
        long root = NativeThread.current();
        check(root > 0 && !NativeThread.supportPendingSignals(), "platform token and signal policy");
        long descriptors = IOUtil.makePipe(true);
        FileDescriptor reader = IOUtil.descriptor((int) (descriptors >>> 32));
        FileDescriptor writer = IOUtil.descriptor((int) descriptors);
        int output = IOUtil.fdVal(writer);
        try {
            MonitorWaiter monitor = new MonitorWaiter();
            Reader worker = new Reader(reader, data);
            monitor.start();
            worker.start();
            Thread.yield();
            Thread.yield();
            check(worker.entered && monitor.token != 0 && worker.token != monitor.token
                    && worker.token != root && monitor.token != root, "distinct carrier tokens");
            NativeThread.signal(monitor.token);
            NativeThread.signal(worker.token);
            Thread.yield();
            check(!worker.isAlive() && worker.received == INTERRUPTED && !worker.isInterrupted(), "targeted NIO wakeup");
            check(monitor.isAlive() && !monitor.isInterrupted(), "monitor wait remains blocked");
            monitor.release();
            monitor.join();

            Reader successor = new Reader(reader, data);
            successor.start();
            Thread.yield();
            check(successor.entered && successor.token != worker.token, "token survives thread retirement");
            NativeThread.signal(worker.token);
            Thread.yield();
            check(successor.isAlive(), "expired carrier signal is ignored");
            IOUtil.write1(output, (byte) 41);
            successor.join();
            check(successor.received == 1, "unrelated I/O completes normally");

            Signaler child = new Signaler(root, output);
            child.start();
            check(SocketDispatcher.read(reader, data, 1) == INTERRUPTED, "worker can signal root I/O");
            NativeThread.signal(root);
            check(SocketDispatcher.read(reader, data, 1) == 1, "signal leaves no pending interrupt");
            check(NativeThread.current() == root && !Thread.currentThread().isInterrupted(), "root interrupt status");
            child.join();
            memory.unpark(Thread.currentThread());
            memory.park(false, 0L);
        } finally {
            UnixDispatcher.close(writer);
            UnixDispatcher.close(reader);
        }
    }

    private static void exerciseBlocking(long data) throws IOException, InterruptedException {
        long descriptors = IOUtil.makePipe(true);
        FileDescriptor reader = IOUtil.descriptor((int) (descriptors >>> 32));
        FileDescriptor writer = IOUtil.descriptor((int) descriptors);
        try {
            IOUtil.configureBlocking(reader, false);
            check(SocketDispatcher.read(reader, data, 8) == UNAVAILABLE, "configure nonblocking");
            IOUtil.configureBlocking(reader, true);
            Reader waiting = new Reader(reader, data);
            waiting.start();
            Thread.yield();
            check(waiting.entered && waiting.isAlive(), "blocking read yields");
            check(IOUtil.write1(IOUtil.fdVal(writer), (byte) 42) == 1, "wake pipe reader");
            waiting.join();
            check(waiting.received == 1, "blocking read completes");

            Reader closing = new Reader(reader, data);
            closing.start();
            Thread.yield();
            check(closing.entered && closing.isAlive(), "pending read before close");
            int fd = IOUtil.fdVal(reader);
            UnixDispatcher.preClose(reader);
            closing.join();
            check(closing.received == INTERRUPTED && IOUtil.fdVal(reader) == fd, "pre-close wakes reader");
            boolean broken = false;
            try { IOUtil.write1(IOUtil.fdVal(writer), (byte) 42); }
            catch (IOException expected) { broken = true; }
            check(broken, "broken pipe");
        } finally {
            UnixDispatcher.close(reader);
            UnixDispatcher.close(writer);
        }
    }

    private static void vector(Unsafe memory, long vectors, long first, long second) {
        memory.putLong(null, vectors, first);
        memory.putLong(null, vectors + 8, 1);
        memory.putLong(null, vectors + 16, second);
        memory.putLong(null, vectors + 24, 1);
    }

    private static void check(boolean condition, String stage) throws IOException {
        if (!condition) {
            System.err.println(stage);
            throw new IOException(stage);
        }
    }
}

final class NativeThread {
    static { init(); }

    static long current() {
        return Thread.currentThread().isVirtual() ? -1L : current0();
    }
    static void signal(long token) { signal0(token); }
    static boolean supportPendingSignals() { return supportPendingSignals0(); }

    private static native void init();
    private static native long current0();
    private static native void signal0(long token);
    private static native boolean supportPendingSignals0();
}

final class IOUtil {
    static native long makePipe(boolean blocking) throws IOException;
    static native int write1(int fd, byte value) throws IOException;
    static native boolean drain(int fd) throws IOException;
    static native int drain1(int fd) throws IOException;
    static native void configureBlocking(FileDescriptor fd, boolean value) throws IOException;
    static native int fdVal(FileDescriptor fd);
    static native void setfdVal(FileDescriptor fd, int value);

    static FileDescriptor descriptor(int number) {
        FileDescriptor fd = new FileDescriptor();
        setfdVal(fd, number);
        return fd;
    }
}

final class SocketDispatcher {
    private static native int read0(FileDescriptor fd, long address, int length) throws IOException;
    private static native int write0(FileDescriptor fd, long address, int length) throws IOException;
    private static native long readv0(FileDescriptor fd, long vectors, int count) throws IOException;
    private static native long writev0(FileDescriptor fd, long vectors, int count) throws IOException;

    static int read(FileDescriptor fd, long data, int length) throws IOException { return read0(fd, data, length); }
    static int write(FileDescriptor fd, long data, int length) throws IOException { return write0(fd, data, length); }
    static long readv(FileDescriptor fd, long vectors, int count) throws IOException { return readv0(fd, vectors, count); }
    static long writev(FileDescriptor fd, long vectors, int count) throws IOException { return writev0(fd, vectors, count); }
}

final class UnixDispatcher {
    private static native void close0(FileDescriptor fd) throws IOException;
    private static native void preClose0(FileDescriptor fd) throws IOException;
    static void close(FileDescriptor fd) throws IOException { close0(fd); }
    static void preClose(FileDescriptor fd) throws IOException { preClose0(fd); }
}

final class UnixFileDispatcherImpl {
    static native void closeIntFD(int fd) throws IOException;
}

final class EPoll {
    private static native int eventSize();
    private static native int eventsOffset();
    static native int create() throws IOException;
    static native int ctl(int selector, int opcode, int fd, int events);
    static native int wait(int selector, long address, int count, int timeout) throws IOException;
    static int size() { return eventSize(); }
    static int flags(Unsafe memory, long event) { return memory.getInt(null, event + eventsOffset()); }
}

final class PollSelectorImpl {
    static native int poll(long records, int count, int timeout) throws IOException;
}
