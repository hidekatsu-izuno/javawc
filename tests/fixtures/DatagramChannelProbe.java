package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import jdk.internal.misc.Unsafe;

public class DatagramChannelImpl {
    private static native void disconnect0(FileDescriptor fd, boolean ipv6) throws IOException;
    private static native int receive0(FileDescriptor fd, long buffer, int length, long sender, boolean connected) throws IOException;
    private static native int send0(FileDescriptor fd, long buffer, int length, long address, int addressLength) throws IOException;

    static int sendRaw(FileDescriptor fd, long buffer, int length, long address, int addressLength) throws IOException {
        return send0(fd, buffer, length, address, addressLength);
    }

    private static int receive(FileDescriptor fd, long buffer, int length, long sender) throws IOException {
        for (int i = 0; i < 5000; i++) {
            int result = receive0(fd, buffer, length, sender, false);
            if (result != -2) return result;
        }
        return -2;
    }

    private static int exercise(boolean ipv6) throws IOException {
        Unsafe memory = new Unsafe();
        long buffer = memory.allocate(8);
        long sender = memory.allocate(28);
        long destination = memory.allocate(28);
        long outputVector = memory.allocate(32);
        long inputVector = memory.allocate(32);
        FileDescriptor client = Net.open(ipv6);
        FileDescriptor first = Net.open(ipv6);
        FileDescriptor second = Net.open(ipv6);
        FileDescriptor alias = Net.open(ipv6);
        try {
            byte[] loopback = ipv6 ? new byte[16] : new byte[] {127, 0, 0, 1};
            if (ipv6) loopback[15] = 1;
            InetAddress local = InetAddress.getByAddress(loopback);
            Net.bind(first, ipv6, local);
            Net.bind(second, ipv6, local);
            int firstPort = Net.port(first);
            int secondPort = Net.port(second);
            IOUtil.configureBlocking(client, false);
            IOUtil.configureBlocking(first, false);
            IOUtil.configureBlocking(second, false);
            Net.setOption(client, 1, 8, 16_384);
            int receiveBuffer = Net.option(client, 1, 8);
            if (receiveBuffer <= 0) return -15;
            if (receive0(first, buffer, 8, sender, false) != -2) return -1;

            Net.connect(ipv6, client, local, firstPort);
            int originalPort = Net.port(client);
            if (originalPort <= 0 || Net.peerPort(client) != firstPort
                || Net.ip(client).getAddress().length != loopback.length) return -2;
            memory.putByte(null, buffer, (byte) 37);
            memory.putByte(null, buffer + 1, (byte) 38);
            if (DatagramDispatcher.write(client, buffer, 2) != 2
                || receive(first, buffer + 2, 1, sender) != 1
                || memory.getByte(null, buffer + 2) != 37
                || NativeSocketAddress.port(memory, sender) != originalPort) return -3;

            disconnect0(client, ipv6);
            if (Net.port(client) != originalPort || Net.option(client, 1, 8) != receiveBuffer) return -4;
            try { Net.peerPort(client); return -5; }
            catch (IOException expected) {}
            try { DatagramDispatcher.write(client, buffer, 1); return -6; }
            catch (IOException expected) {}
            int size = NativeSocketAddress.encode(memory, destination, loopback, originalPort);
            if (send0(second, buffer + 1, 1, destination, size) != 1
                || receive(client, buffer + 2, 8 - 2, sender) != 1
                || memory.getByte(null, buffer + 2) != 38
                || NativeSocketAddress.port(memory, sender) != secondPort) return -7;

            Net.connect(ipv6, client, local, secondPort);
            Net.connect(ipv6, second, local, originalPort);
            if (Net.port(client) != originalPort || Net.peerPort(client) != secondPort
                || DatagramDispatcher.write(second, 0, 0) != 0
                || receive(client, buffer, 8, sender) != 0
                || NativeSocketAddress.port(memory, sender) != secondPort) return -8;
            for (int i = 0; i < 4; i++) {
                disconnect0(client, ipv6);
                if (Net.port(client) != originalPort || Net.option(client, 1, 8) != receiveBuffer) return -9;
                Net.connect(ipv6, client, local, secondPort);
            }
            vector(memory, outputVector, buffer, buffer + 1);
            vector(memory, inputVector, buffer + 3, buffer + 6);
            if (DatagramDispatcher.gather(client, outputVector, 2) != 2) return -10;
            long scattered = -2;
            for (int i = 0; i < 5000 && scattered == -2; i++) {
                scattered = DatagramDispatcher.scatter(second, inputVector, 2);
            }
            if (scattered != 2 || memory.getByte(null, buffer + 3) != 37
                || memory.getByte(null, buffer + 6) != 38) return -11;
            int selected = select(memory, client, second, alias, buffer);
            if (selected != 0) return selected;

            int aliasDescriptor = IOUtil.fdVal(alias);
            DatagramDispatcher.duplicate(client, alias);
            if (IOUtil.fdVal(alias) != aliasDescriptor || Net.port(alias) != originalPort) return -12;
            int descriptor = IOUtil.fdVal(client);
            UnixDispatcher.preClose(client);
            UnixDispatcher.preClose(client);
            if (IOUtil.fdVal(client) != descriptor || DatagramDispatcher.read(client, buffer, 2) != -3
                || DatagramDispatcher.gather(client, outputVector, 2) != -3) return -13;
            UnixDispatcher.close(client);
            if (IOUtil.fdVal(client) != -1 || Net.port(alias) != originalPort
                || DatagramDispatcher.gather(alias, outputVector, 2) != 2
                || receive(second, buffer + 2, 2, sender) != 2) return -14;
            return 42;
        } finally {
            UnixDispatcher.close(client);
            UnixDispatcher.close(first);
            UnixDispatcher.close(second);
            UnixDispatcher.close(alias);
            memory.free(inputVector);
            memory.free(outputVector);
            memory.free(destination);
            memory.free(sender);
            memory.free(buffer);
        }
    }

    private static int select(Unsafe memory, FileDescriptor sender, FileDescriptor receiver,
                              FileDescriptor unbound, long data)
            throws IOException {
        int outer = EPoll.create();
        int inner = EPoll.create();
        EventFD wakeup = new EventFD();
        int socket = IOUtil.fdVal(receiver);
        int unboundFd = IOUtil.fdVal(unbound);
        int readOnce = 1 | (1 << 30);
        long events = memory.allocate(2 * EPoll.SIZE);
        try {
            if (IOUtil.fdLimit() < 1024 || EPoll.ctl(outer, 1, inner, 1) != 0
                || EPoll.ctl(inner, 1, outer, 1) != 40
                || EPoll.ctl(inner, 3, socket, readOnce) != 2
                || EPoll.ctl(inner, 1, socket, readOnce) != 0
                || EPoll.ctl(inner, 1, socket, readOnce) != 17
                || EPoll.ctl(inner, 1, wakeup.fd, 1) != 0
                || EPoll.ctl(inner, 1, unboundFd, 1) != 0
                || EPoll.wait(outer, events, 2, 0) != 0 || Net.port(unbound) != 0
                || EPoll.ctl(inner, 2, unboundFd, 0) != 0) return -15;
            if (DatagramDispatcher.write(sender, data, 1) != 1
                || EPoll.wait(outer, events, 2, 500) != 1
                || EPoll.descriptor(memory, events) != inner
                || EPoll.wait(inner, events, 2, 0) != 1
                || EPoll.descriptor(memory, events) != socket
                || EPoll.events(memory, events) != 1
                || EPoll.wait(inner, events, 2, 0) != 0) return -16;
            if (EPoll.ctl(inner, 3, socket, readOnce) != 0
                || EPoll.wait(inner, events, 2, 0) != 1
                || DatagramDispatcher.read(receiver, data + 2, 1) != 1
                || memory.getByte(null, data + 2) != 37
                || EPoll.ctl(inner, 3, socket, 4) != 0
                || EPoll.wait(inner, events, 2, 500) != 1
                || EPoll.events(memory, events) != 4) return -17;

            wakeup.set();
            wakeup.set();
            if (EPoll.wait(inner, events, 2, 0) != 2
                || EPoll.descriptor(memory, events) != wakeup.fd
                || EPoll.events(memory, events) != 1
                || EPoll.descriptor(memory, events + EPoll.SIZE) != socket
                || EPoll.events(memory, events + EPoll.SIZE) != 4
                || !wakeup.drain() || wakeup.drain()
                || EPoll.ctl(inner, 2, socket, 0) != 0
                || EPoll.wait(outer, events, 2, 2) != 0) return -18;
            return 0;
        } finally {
            wakeup.close();
            UnixFileDispatcherImpl.closeIntFD(inner);
            UnixFileDispatcherImpl.closeIntFD(outer);
            memory.free(events);
        }
    }

    private static void vector(Unsafe memory, long address, long first, long second) {
        memory.putLong(null, address, first);
        memory.putLong(null, address + 8, 1);
        memory.putLong(null, address + 16, second);
        memory.putLong(null, address + 24, 1);
    }

    public static int ipv4() throws IOException { return exercise(false); }
    public static int ipv6() throws IOException { return exercise(true); }
}

final class Net {
    private static native boolean isIPv6Available0();
    private static native boolean canIPv6SocketJoinIPv4Group0();
    private static native boolean isReusePortAvailable0();
    private static native int socket0(boolean ipv6, boolean stream, boolean reuse, boolean fastLoopback);
    private static native void bind0(FileDescriptor fd, boolean ipv6, boolean exclusive, InetAddress address, int port) throws IOException;
    private static native int connect0(boolean ipv6, FileDescriptor fd, InetAddress address, int port) throws IOException;
    private static native InetAddress localInetAddress(FileDescriptor fd) throws IOException;
    private static native int localPort(FileDescriptor fd) throws IOException;
    private static native int remotePort(FileDescriptor fd) throws IOException;
    static native void listen(FileDescriptor fd, int backlog) throws IOException;
    static native int accept(FileDescriptor fd, FileDescriptor accepted, InetSocketAddress[] peer) throws IOException;
    static native boolean pollConnect(FileDescriptor fd, long timeout) throws IOException;
    static native int poll(FileDescriptor fd, int events, long timeout) throws IOException;
    static native int available(FileDescriptor fd) throws IOException;
    static native int sendOOB(FileDescriptor fd, byte value) throws IOException;
    static native boolean discardOOB(FileDescriptor fd) throws IOException;
    private static native int joinOrDrop4(boolean join, FileDescriptor fd, int group, int interf, int source) throws IOException;
    private static native int blockOrUnblock4(boolean block, FileDescriptor fd, int group, int interf, int source) throws IOException;
    private static native int joinOrDrop6(boolean join, FileDescriptor fd, byte[] group, int index, byte[] source) throws IOException;
    static native int blockOrUnblock6(boolean block, FileDescriptor fd, byte[] group, int index, byte[] source) throws IOException;
    static native void setInterface4(FileDescriptor fd, int address) throws IOException;
    static native int getInterface4(FileDescriptor fd) throws IOException;
    static native void setInterface6(FileDescriptor fd, int index) throws IOException;
    static native int getInterface6(FileDescriptor fd) throws IOException;
    static native short pollinValue();
    private static native int getIntOption0(FileDescriptor fd, boolean convert, int level, int option) throws IOException;
    private static native void setIntOption0(FileDescriptor fd, boolean convert, int level, int option, int value, boolean ipv6) throws IOException;
    static native void shutdown(FileDescriptor fd, int how) throws IOException;
    static boolean ipv6Available() { return isIPv6Available0(); }
    static boolean reusePortAvailable() { return isReusePortAvailable0(); }
    static boolean dualStackMulticast() { return isIPv6Available0() && canIPv6SocketJoinIPv4Group0(); }
    static int membership4(boolean join, FileDescriptor fd, int group, int interf, int source) throws IOException {
        return joinOrDrop4(join, fd, group, interf, source);
    }
    static int filter4(boolean block, FileDescriptor fd, int group, int interf, int source) throws IOException {
        return blockOrUnblock4(block, fd, group, interf, source);
    }
    static int membership6(boolean join, FileDescriptor fd, byte[] group, int index, byte[] source) throws IOException {
        return joinOrDrop6(join, fd, group, index, source);
    }
    static FileDescriptor open(boolean ipv6) {
        return open(ipv6, false);
    }
    static FileDescriptor open(boolean ipv6, boolean stream) {
        return open(ipv6, stream, false);
    }
    static FileDescriptor open(boolean ipv6, boolean stream, boolean reuse) {
        FileDescriptor fd = new FileDescriptor();
        IOUtil.setfdVal(fd, socket0(ipv6, stream, reuse, false));
        return fd;
    }
    static void bind(FileDescriptor fd, boolean ipv6, InetAddress address) throws IOException { bindAt(fd, ipv6, address, 0); }
    static void bindAt(FileDescriptor fd, boolean ipv6, InetAddress address, int port) throws IOException { bind0(fd, ipv6, false, address, port); }
    static void connect(boolean ipv6, FileDescriptor fd, InetAddress address, int port) throws IOException {
        if (connect0(ipv6, fd, address, port) != 1) throw new AssertionError();
    }
    static int beginConnect(boolean ipv6, FileDescriptor fd, InetAddress address, int port) throws IOException {
        return connect0(ipv6, fd, address, port);
    }
    static InetAddress ip(FileDescriptor fd) throws IOException { return localInetAddress(fd); }
    static int port(FileDescriptor fd) throws IOException { return localPort(fd); }
    static int peerPort(FileDescriptor fd) throws IOException { return remotePort(fd); }
    static int option(FileDescriptor fd, int level, int option) throws IOException { return getIntOption0(fd, true, level, option); }
    static void setOption(FileDescriptor fd, int level, int option, int value) throws IOException {
        setIntOption0(fd, true, level, option, value, false);
    }
}

final class IOUtil {
    static native int fdLimit();
    static native boolean drain(int fd) throws IOException;
    static native int fdVal(FileDescriptor fd);
    static native void setfdVal(FileDescriptor fd, int value);
    static native void configureBlocking(FileDescriptor fd, boolean block) throws IOException;
}

final class EPoll {
    static final int SIZE = eventSize();
    private static native int eventSize();
    private static native int eventsOffset();
    private static native int dataOffset();
    static native int create() throws IOException;
    static native int ctl(int epfd, int opcode, int fd, int events);
    static native int wait(int epfd, long address, int count, int timeout) throws IOException;
    static int descriptor(Unsafe memory, long address) { return memory.getInt(null, address + dataOffset()); }
    static int events(Unsafe memory, long address) { return memory.getInt(null, address + eventsOffset()); }
}

final class EventFD {
    final int fd;
    private static native int eventfd0() throws IOException;
    private static native int set0(int fd) throws IOException;
    EventFD() throws IOException {
        fd = eventfd0();
        FileDescriptor descriptor = new FileDescriptor();
        IOUtil.setfdVal(descriptor, fd);
        IOUtil.configureBlocking(descriptor, false);
    }
    void set() throws IOException { if (set0(fd) != 8) throw new AssertionError(); }
    boolean drain() throws IOException { return IOUtil.drain(fd); }
    void close() throws IOException { UnixFileDispatcherImpl.closeIntFD(fd); }
}

final class UnixFileDispatcherImpl {
    static native void closeIntFD(int fd) throws IOException;
}

final class UnixDispatcher {
    private static native void close0(FileDescriptor fd) throws IOException;
    private static native void preClose0(FileDescriptor fd) throws IOException;
    static void close(FileDescriptor fd) throws IOException { close0(fd); }
    static void preClose(FileDescriptor fd) throws IOException { preClose0(fd); }
}

final class DatagramDispatcher {
    private static native int read0(FileDescriptor fd, long address, int length) throws IOException;
    private static native int write0(FileDescriptor fd, long address, int length) throws IOException;
    private static native long readv0(FileDescriptor fd, long address, int count) throws IOException;
    private static native long writev0(FileDescriptor fd, long address, int count) throws IOException;
    private static native void dup0(FileDescriptor original, FileDescriptor copy) throws IOException;
    static int read(FileDescriptor fd, long address, int length) throws IOException { return read0(fd, address, length); }
    static int write(FileDescriptor fd, long address, int length) throws IOException { return write0(fd, address, length); }
    static long scatter(FileDescriptor fd, long address, int count) throws IOException { return readv0(fd, address, count); }
    static long gather(FileDescriptor fd, long address, int count) throws IOException { return writev0(fd, address, count); }
    static void duplicate(FileDescriptor original, FileDescriptor copy) throws IOException { dup0(original, copy); }
}

final class NativeSocketAddress {
    private static native int AFINET();
    private static native int AFINET6();
    private static native int sizeofSockAddr4();
    private static native int sizeofSockAddr6();
    private static native int offsetFamily();
    private static native int offsetSin4Port();
    private static native int offsetSin6Port();
    private static native int offsetSin4Addr();
    private static native int offsetSin6Addr();

    static int port(Unsafe memory, long address) {
        int family = memory.getShort(null, address + offsetFamily());
        int offset = family == AFINET() ? offsetSin4Port() : offsetSin6Port();
        return (memory.getByte(null, address + offset) & 255) << 8
             | (memory.getByte(null, address + offset + 1) & 255);
    }

    static int encode(Unsafe memory, long address, byte[] bytes, int port) {
        boolean ipv6 = bytes.length == 16;
        memory.putShort(null, address + offsetFamily(), (short) (ipv6 ? AFINET6() : AFINET()));
        int offset = ipv6 ? offsetSin6Port() : offsetSin4Port();
        memory.putByte(null, address + offset, (byte) (port >>> 8));
        memory.putByte(null, address + offset + 1, (byte) port);
        offset = ipv6 ? offsetSin6Addr() : offsetSin4Addr();
        for (int i = 0; i < bytes.length; i++) memory.putByte(null, address + offset + i, bytes[i]);
        return ipv6 ? sizeofSockAddr6() : sizeofSockAddr4();
    }
}
