package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.net.InetAddress;
import jdk.internal.misc.Unsafe;

public class InheritedChannel {
    private static native void initIDs();
    private static native int dup(int fd) throws IOException;
    private static native void dup2(int source, int target) throws IOException;
    private static native int open0(String path, int flags) throws IOException;
    private static native void close0(int fd) throws IOException;
    private static native int soType0(int fd);
    private static native int addressFamily(int fd);
    private static native InetAddress inetPeerAddress0(int fd);
    private static native byte[] unixPeerAddress0(int fd);
    private static native int peerPort0(int fd);
    private static native boolean isConnected(int fd);

    static { initIDs(); }

    public static int ordinary() throws IOException {
        int nil = open0("/dev/null", 2);
        int fd = dup(0);
        try {
            check(fd != nil && soType0(fd) == -1 && addressFamily(fd) == -1 && !isConnected(fd));
            try {
                open0("/etc/passwd", 0);
                throw new AssertionError("unexpected path accepted");
            } catch (IOException expected) {}
            return 42;
        } finally {
            close0(fd);
            close0(nil);
        }
    }

    public static int unixStream() throws IOException {
        int nil = open0("/dev/null", 2);
        int fd = dup(0);
        int copy = dup(fd);
        try {
            check(soType0(fd) == 1 && addressFamily(fd) == 3 && isConnected(fd));
            check(inetPeerAddress0(fd) == null && peerPort0(fd) == -1);
            check(unixPeerAddress0(fd).length == 0);
            close0(fd);
            check(soType0(fd) == -1 && soType0(copy) == 1);
            try {
                close0(fd);
                throw new AssertionError("closed descriptor was accepted");
            } catch (IOException expected) {}
            check(exchange(copy, true) == 42);
            dup2(nil, 0);
            dup2(nil, 1);
            dup2(nil, 2);
            System.out.print("detached guest stdout");
            System.err.print("detached guest stderr");
            return ordinary();
        } finally {
            close0(copy);
            close0(nil);
        }
    }

    public static int udpSocket() throws IOException {
        int fd = dup(0);
        try {
            check(soType0(fd) == 2 && addressFamily(fd) == 1 && isConnected(fd));
            InetAddress peer = inetPeerAddress0(fd);
            byte[] bytes = peer.getAddress();
            check(bytes.length == 4 && bytes[0] == 127 && bytes[3] == 1);
            check(peerPort0(fd) > 0 && unixPeerAddress0(fd) == null);
            return exchange(fd, false);
        } finally {
            close0(fd);
        }
    }

    public static int listener() throws IOException {
        int fd = dup(0);
        try {
            check(soType0(fd) == 1 && addressFamily(fd) == 1 && !isConnected(fd));
            check(inetPeerAddress0(fd) == null && peerPort0(fd) == -1);
            return 42;
        } finally {
            close0(fd);
        }
    }

    private static int exchange(int fd, boolean expectEof) throws IOException {
        FileDescriptor descriptor = new FileDescriptor(fd);
        Unsafe memory = new Unsafe();
        long data = memory.allocateMemory0(1L);
        try {
            check(SocketDispatcher.read(descriptor, data, 1) == 1);
            check(memory.getByte(null, data) == 41);
            memory.putByte(null, data, (byte) 42);
            check(SocketDispatcher.write(descriptor, data, 1) == 1);
            if (expectEof) check(SocketDispatcher.read(descriptor, data, 1) == -1);
            return 42;
        } finally {
            memory.freeMemory0(data);
        }
    }

    private static void check(boolean condition) {
        if (!condition) throw new AssertionError("inherited channel");
    }
}

final class SocketDispatcher {
    private static native int read0(FileDescriptor fd, long address, int length) throws IOException;
    private static native int write0(FileDescriptor fd, long address, int length) throws IOException;

    static int read(FileDescriptor fd, long address, int length) throws IOException {
        return read0(fd, address, length);
    }

    static int write(FileDescriptor fd, long address, int length) throws IOException {
        return write0(fd, address, length);
    }
}
