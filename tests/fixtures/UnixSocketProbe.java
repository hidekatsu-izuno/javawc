package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import jdk.internal.misc.Unsafe;

public class UnixSocketProbe {
    public static int exercise() throws IOException {
        check(UnixDomainSockets.supported(), "Unix-domain support");
        FileDescriptor listener = UnixDomainSockets.open();
        FileDescriptor client = UnixDomainSockets.open();
        FileDescriptor accepted = new FileDescriptor();
        Object[] peer = new Object[1];
        Unsafe memory = new Unsafe();
        long data = memory.allocate(1);
        long event = memory.allocate(EPoll.SIZE);
        int selector = EPoll.create();
        try {
            check(UnixDomainSockets.local(listener).length == 0, "unnamed socket");
            denyBind(listener, "/not-preopened/listener.sock");
            denyBind(listener, "/data/escape/rejected.sock");
            denyConnect(client, "/data/outside.sock");
            UnixDomainSockets.bind(listener, bytes("/data/listener.sock"));
            Net.listen(listener, 8);
            check(pathEquals(UnixDomainSockets.local(listener), "/data/listener.sock"), "guest listener pathname");
            IOUtil.configureBlocking(listener, false);
            check(UnixDomainSockets.accept(listener, accepted, peer) == -2, "nonblocking empty listener");
            int listenerFd = IOUtil.fdVal(listener);
            check(EPoll.ctl(selector, 1, listenerFd, 1) == 0, "register Unix-domain listener");

            UnixDomainSockets.bind(client, bytes("/data/client.sock"));
            check(UnixDomainSockets.connect(client, bytes("/data/alias.sock")) == 1, "connect through a symlink within the mount");
            check(EPoll.wait(selector, event, 1, 2000) == 1 && EPoll.descriptor(memory, event) == listenerFd,
                "Unix-domain listener readiness");
            check(UnixDomainSockets.accept(listener, accepted, peer) == 1, "accept Unix-domain connection");
            check(pathEquals((byte[]) peer[0], "/data/client.sock"), "guest peer pathname");
            UnixDispatcher.close(listener);
            check(pathEquals(UnixDomainSockets.local(accepted), "/data/listener.sock"), "accepted socket retains its local name");

            memory.putByte(null, data, (byte) 42);
            check(SocketDispatcher.write(client, data, 1) == 1 && SocketDispatcher.read(accepted, data, 1) == 1
                && memory.getByte(null, data) == 42, "Unix-domain payload");
            Net.shutdown(client, 1);
            check(SocketDispatcher.read(accepted, data, 1) == -1, "Unix-domain half-close");
            return 42;
        } finally {
            UnixDispatcher.close(accepted);
            UnixDispatcher.close(client);
            UnixDispatcher.close(listener);
            UnixFileDispatcherImpl.closeIntFD(selector);
            memory.free(event);
            memory.free(data);
        }
    }

    private static void denyBind(FileDescriptor fd, String path) throws IOException {
        try {
            UnixDomainSockets.bind(fd, bytes(path));
            throw new AssertionError("out-of-mount socket path accepted");
        } catch (IOException expected) {}
    }

    private static void denyConnect(FileDescriptor fd, String path) throws IOException {
        try {
            UnixDomainSockets.connect(fd, bytes(path));
            throw new AssertionError("out-of-mount socket connection accepted");
        } catch (IOException expected) {}
    }

    private static byte[] bytes(String path) {
        byte[] bytes = new byte[path.length()];
        for (int i = 0; i < bytes.length; i++) bytes[i] = (byte) path.charAt(i);
        return bytes;
    }

    private static boolean pathEquals(byte[] bytes, String path) {
        if (bytes.length != path.length()) return false;
        for (int i = 0; i < bytes.length; i++) if (bytes[i] != path.charAt(i)) return false;
        return true;
    }

    private static void check(boolean condition, String message) {
        if (!condition) {
            System.err.println(message);
            throw new AssertionError(message);
        }
    }
}

final class UnixDomainSockets {
    static boolean supported() { return init(); }
    static FileDescriptor open() throws IOException {
        FileDescriptor fd = new FileDescriptor();
        IOUtil.setfdVal(fd, socket0());
        return fd;
    }
    static byte[] local(FileDescriptor fd) throws IOException { return localAddress0(fd); }
    static void bind(FileDescriptor fd, byte[] path) throws IOException { bind0(fd, path); }
    static int connect(FileDescriptor fd, byte[] path) throws IOException { return connect0(fd, path); }
    static int accept(FileDescriptor fd, FileDescriptor accepted, Object[] peer) throws IOException {
        return accept0(fd, accepted, peer);
    }

    private static native boolean init();
    private static native int socket0() throws IOException;
    private static native byte[] localAddress0(FileDescriptor fd) throws IOException;
    private static native void bind0(FileDescriptor fd, byte[] path) throws IOException;
    private static native int connect0(FileDescriptor fd, byte[] path) throws IOException;
    private static native int accept0(FileDescriptor fd, FileDescriptor accepted, Object[] peer) throws IOException;
}
