package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import jdk.internal.misc.Unsafe;

public class TcpProbe {
    public static int exercise() throws IOException {
        exercise(false);
        if (Net.ipv6Available()) exercise(true);
        return 42;
    }

    private static void exercise(boolean ipv6) throws IOException {
        byte[] address = ipv6 ? new byte[16] : new byte[] {127, 0, 0, 1};
        if (ipv6) address[15] = 1;
        InetAddress loopback = InetAddress.getByAddress(address);
        Unsafe memory = new Unsafe();
        long event = memory.allocate(EPoll.SIZE);
        long buffer = memory.allocate(8L);
        int selector = EPoll.create();
        boolean preferIpv6 = Net.ipv6Available();
        FileDescriptor server = Net.open(preferIpv6, true);
        FileDescriptor client = Net.open(preferIpv6, true);
        FileDescriptor accepted = new FileDescriptor();
        InetSocketAddress[] peer = new InetSocketAddress[1];
        try {
            Net.setOption(server, 1, 8, 16_384);
            Net.setOption(client, 1, 7, 16_384);
            Net.setOption(client, 1, 9, 1);
            Net.setOption(client, 6, 4, 25);
            int serverBuffer = Net.option(server, 1, 8);
            int clientBuffer = Net.option(client, 1, 7);
            check(serverBuffer > 0 && clientBuffer > 0 && Net.option(client, 1, 9) == 1, "pre-connect socket options");
            try {
                Net.option(client, 1, 9999);
                throw new AssertionError("unknown socket option accepted");
            } catch (IOException expected) { }
            Net.bind(server, preferIpv6, loopback);
            int serverPort = Net.port(server);
            check(serverPort > 0 && Net.ip(server).getAddress().length == address.length, "bound endpoint");
            check(Net.option(server, 1, 8) == serverBuffer, "receive buffer survives bind");
            Net.listen(server, 8);
            IOUtil.configureBlocking(server, false);
            check(Net.accept(server, accepted, peer) == -2 && IOUtil.fdVal(accepted) == -1, "empty listener");
            check(EPoll.ctl(selector, 1, IOUtil.fdVal(server), 1) == 0, "listener registration");

            IOUtil.configureBlocking(client, false);
            int connect = Net.beginConnect(preferIpv6, client, loopback, serverPort);
            check((connect == 0 || connect == 1) && Net.pollConnect(client, 2000), "connect completion");
            check(Net.option(client, 1, 7) == clientBuffer && Net.option(client, 1, 9) == 1
                && Net.option(client, 6, 4) == 25, "socket options survive address selection");
            check(EPoll.wait(selector, event, 1, 2000) == 1 && EPoll.descriptor(memory, event) == IOUtil.fdVal(server), "listener readability");
            check(Net.accept(server, accepted, peer) == 1 && peer[0].getPort() == Net.port(client), "accept peer port");
            check(peer[0].getAddress().getAddress().length == address.length
                && Net.port(accepted) == serverPort && Net.peerPort(client) == serverPort, "connected addresses");
            check(EPoll.ctl(selector, 2, IOUtil.fdVal(server), 0) == 0
                && EPoll.ctl(selector, 1, IOUtil.fdVal(accepted), 1) == 0, "stream registration");

            IOUtil.configureBlocking(accepted, false);
            check(Net.available(accepted) == 0 && Net.poll(accepted, Net.pollinValue(), 0) == 0
                && SocketDispatcher.read(accepted, buffer, 1) == -2, "empty connected stream");
            memory.putByte(null, buffer, (byte) 41);
            IOUtil.configureBlocking(client, true);
            check(SocketDispatcher.write(client, buffer, 1) == 1, "client write");
            check(Net.poll(accepted, Net.pollinValue(), 2000) == Net.pollinValue(), "single-socket poll");
            check(Net.available(accepted) == 1 && Net.available(accepted) == 1, "available preserves queued data");
            check(EPoll.wait(selector, event, 1, 0) == 1 && EPoll.descriptor(memory, event) == IOUtil.fdVal(accepted), "stream readability after available");
            IOUtil.configureBlocking(accepted, true);
            check(SocketDispatcher.read(accepted, buffer + 1, 1) == 1 && memory.getByte(null, buffer + 1) == 41, "server read");

            Net.shutdown(client, 1);
            check(SocketDispatcher.read(accepted, buffer + 1, 1) == -1 && Net.available(accepted) == 0, "half-close EOF");
            memory.putByte(null, buffer, (byte) 42);
            check(SocketDispatcher.write(accepted, buffer, 1) == 1, "server reply");
            check(SocketDispatcher.read(client, buffer + 1, 1) == 1 && memory.getByte(null, buffer + 1) == 42, "receive after half-close");
            check(SocketDispatcher.write(accepted, buffer, 1) == 1
                && Net.poll(client, Net.pollinValue(), 2000) == Net.pollinValue() && Net.available(client) == 1, "buffer data before shutdown");
            Net.shutdown(client, 0);
            check(Net.available(client) == 0 && SocketDispatcher.read(client, buffer + 1, 1) == -1, "read shutdown clears queued data");
            UnixDispatcher.preClose(accepted);
            check(SocketDispatcher.read(accepted, buffer, 1) == -3, "preclosed stream status");
        } finally {
            UnixDispatcher.close(accepted);
            UnixDispatcher.close(client);
            UnixDispatcher.close(server);
            UnixFileDispatcherImpl.closeIntFD(selector);
            memory.free(buffer);
            memory.free(event);
        }
    }

    public static int exerciseNative() throws IOException {
        boolean dualStack = Net.ipv6Available();
        FileDescriptor server = Net.open(dualStack, true, true);
        try {
            check(Net.option(server, 1, 2) == 1, "reuse address before bind");
            InetAddress wildcard = InetAddress.getByAddress(new byte[dualStack ? 16 : 4]);
            Net.bind(server, dualStack, wildcard);
            Net.listen(server, 8);
            int port = Net.port(server);
            testUrgent(server, port, dualStack, new byte[] {127, 0, 0, 1});
            if (dualStack) {
                byte[] ipv6 = new byte[16];
                ipv6[15] = 1;
                testUrgent(server, port, true, ipv6);
            }
            return 42;
        } finally {
            UnixDispatcher.close(server);
        }
    }

    private static void testUrgent(FileDescriptor server, int port, boolean dualStack, byte[] remote) throws IOException {
        final int priority = 2;
        Unsafe memory = new Unsafe();
        long event = memory.allocate(EPoll.SIZE);
        long buffer = memory.allocate(1L);
        int selector = EPoll.create();
        FileDescriptor client = Net.open(dualStack, true);
        FileDescriptor accepted = new FileDescriptor();
        try {
            check(Net.option(client, 1, 13) == -1, "disabled linger returns -1");
            Net.setOption(client, 1, 13, 4);
            Net.setOption(client, 6, 1, 1);
            check(Net.option(client, 1, 13) == 4 && Net.option(client, 6, 1) == 1, "linger and nodelay applied");
            Net.setOption(client, 1, 13, -1);
            Net.connect(dualStack, client, InetAddress.getByAddress(remote), port);
            InetSocketAddress[] peer = new InetSocketAddress[1];
            check(Net.accept(server, accepted, peer) == 1
                && peer[0].getAddress().getAddress().length == remote.length, "dual-stack peer");

            int fd = IOUtil.fdVal(accepted);
            check(EPoll.ctl(selector, 1, fd, priority) == 0 && !Net.discardOOB(accepted), "empty urgent queue");
            check(Net.sendOOB(client, (byte) 0xff) == 1, "send TCP urgent byte");
            check(Net.poll(accepted, priority, 2000) == priority && EPoll.wait(selector, event, 1, 2000) == 1
                && EPoll.events(memory, event) == priority, "urgent readiness");
            check(Net.discardOOB(accepted) && !Net.discardOOB(accepted), "discard queued urgent byte");
            memory.putByte(null, buffer, (byte) 42);
            check(SocketDispatcher.write(client, buffer, 1) == 1 && SocketDispatcher.read(accepted, buffer, 1) == 1
                && memory.getByte(null, buffer) == 42, "ordinary data after urgent data");

            Net.setOption(accepted, 1, 10, 1);
            check(Net.option(accepted, 1, 10) == 1 && Net.sendOOB(client, (byte) 0xff) == 1, "inline urgent data enabled");
            check(SocketDispatcher.read(accepted, buffer, 1) == 1 && memory.getByte(null, buffer) == (byte) 0xff,
                "urgent byte delivered in the ordinary stream");
        } finally {
            UnixDispatcher.close(accepted);
            UnixDispatcher.close(client);
            UnixFileDispatcherImpl.closeIntFD(selector);
            memory.free(buffer);
            memory.free(event);
        }
    }

    private static void check(boolean condition, String message) {
        if (!condition) {
            System.err.println(message);
            throw new AssertionError(message);
        }
    }
}

final class SocketDispatcher {
    private static native int read0(FileDescriptor fd, long buffer, int length) throws IOException;
    private static native int write0(FileDescriptor fd, long buffer, int length) throws IOException;
    static int read(FileDescriptor fd, long buffer, int length) throws IOException { return read0(fd, buffer, length); }
    static int write(FileDescriptor fd, long buffer, int length) throws IOException { return write0(fd, buffer, length); }
}
