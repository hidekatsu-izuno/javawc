package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.net.InetAddress;
import jdk.internal.misc.Unsafe;

public class MulticastProbe {
    private static final int LOOPBACK = 0x7f000001;
    private static final int SECOND = 0x7f000002;
    private static final int GROUP = 0xefff4d2a;

    public static int exercise() throws IOException {
        exercise4(false);
        if (Net.dualStackMulticast()) exercise4(true);
        if (Net.ipv6Available() && LoopbackInterface.INDEX > 0) exercise6(LoopbackInterface.INDEX);
        return 42;
    }

    private static void exercise4(boolean ipv6) throws IOException {
        Unsafe memory = new Unsafe();
        long data = memory.allocate(1);
        long target = memory.allocate(28);
        FileDescriptor receiver = Net.open(ipv6);
        FileDescriptor first = Net.open(ipv6);
        FileDescriptor second = Net.open(ipv6);
        try {
            Net.bind(receiver, ipv6, InetAddress.getByAddress(new byte[ipv6 ? 16 : 4]));
            int length = NativeSocketAddress.encode(memory, target, bytes(GROUP), Net.port(receiver));
            Net.bind(first, ipv6, InetAddress.getByAddress(bytes(LOOPBACK)));
            Net.bind(second, ipv6, InetAddress.getByAddress(bytes(SECOND)));
            configureSender(first);
            configureSender(second);
            if (Net.reusePortAvailable()) {
                Net.setOption(first, 1, 15, 1);
                check(Net.option(first, 1, 15) == 1, "reuse port option");
            }
            check(Net.membership4(true, receiver, GROUP, LOOPBACK, 0) == 0, "join IPv4 group");
            send(first, memory, data, target, length, 41);
            check(read(receiver, memory, data) == 41, "receive multicast payload");

            check(Net.filter4(true, receiver, GROUP, LOOPBACK, LOOPBACK) == 0, "block IPv4 source");
            send(first, memory, data, target, length, 77);
            send(second, memory, data, target, length, 42);
            check(read(receiver, memory, data) == 42, "blocked IPv4 source is filtered");
            check(Net.filter4(false, receiver, GROUP, LOOPBACK, LOOPBACK) == 0, "unblock IPv4 source");
            send(first, memory, data, target, length, 43);
            check(read(receiver, memory, data) == 43, "unblocked IPv4 source delivers data");

            check(Net.membership4(false, receiver, GROUP, LOOPBACK, 0) == 0, "leave IPv4 group");
            send(first, memory, data, target, length, 78);
            check(Net.poll(receiver, Net.pollinValue(), 20) == 0, "left group does not deliver data");

            check(Net.membership4(true, receiver, GROUP, LOOPBACK, SECOND) == 0, "join source-specific IPv4 group");
            send(first, memory, data, target, length, 79);
            send(second, memory, data, target, length, 44);
            check(read(receiver, memory, data) == 44, "only the selected IPv4 source delivers data");
            check(Net.membership4(false, receiver, GROUP, LOOPBACK, SECOND) == 0, "leave source-specific IPv4 group");
        } finally {
            UnixDispatcher.close(receiver);
            UnixDispatcher.close(first);
            UnixDispatcher.close(second);
            memory.free(target);
            memory.free(data);
        }
    }

    private static void exercise6(int index) throws IOException {
        FileDescriptor receiver = Net.open(true);
        byte[] group = new byte[16];
        group[0] = (byte) 0xff;
        group[1] = 2;
        group[15] = 42;
        byte[] source = new byte[16];
        source[15] = 1;
        try {
            Net.bind(receiver, true, InetAddress.getByAddress(new byte[16]));
            Net.setInterface6(receiver, index);
            Net.setOption(receiver, 41, 18, 2);
            Net.setOption(receiver, 41, 19, 1);
            check(Net.getInterface6(receiver) == index && Net.option(receiver, 41, 18) == 2
                && Net.option(receiver, 41, 19) == 1, "IPv6 interface and options");
            check(Net.membership6(true, receiver, group, index, null) == 0, "join IPv6 group");
            check(Net.blockOrUnblock6(true, receiver, group, index, source) == 0, "block IPv6 source");
            check(Net.blockOrUnblock6(false, receiver, group, index, source) == 0, "unblock IPv6 source");
            check(Net.membership6(false, receiver, group, index, null) == 0, "leave IPv6 group");
            check(Net.membership6(true, receiver, group, index, source) == 0, "join source-specific IPv6 group");
            check(Net.membership6(false, receiver, group, index, source) == 0, "leave source-specific IPv6 group");
        } finally {
            UnixDispatcher.close(receiver);
        }
    }

    private static void configureSender(FileDescriptor fd) throws IOException {
        Net.setInterface4(fd, LOOPBACK);
        Net.setOption(fd, 0, 33, 0);
        Net.setOption(fd, 0, 34, 1);
        check(Net.getInterface4(fd) == LOOPBACK && Net.option(fd, 0, 33) == 0
            && Net.option(fd, 0, 34) == 1, "IPv4 interface and options");
    }

    private static byte[] bytes(int address) {
        return new byte[] {(byte) (address >>> 24), (byte) (address >>> 16), (byte) (address >>> 8), (byte) address};
    }

    private static void send(FileDescriptor fd, Unsafe memory, long data, long target, int length, int value) throws IOException {
        memory.putByte(null, data, (byte) value);
        check(DatagramChannelImpl.sendRaw(fd, data, 1, target, length) == 1, "send multicast packet");
    }

    private static int read(FileDescriptor fd, Unsafe memory, long data) throws IOException {
        check(Net.poll(fd, Net.pollinValue(), 1000) == Net.pollinValue(), "multicast packet ready");
        check(DatagramDispatcher.read(fd, data, 1) == 1, "read multicast packet");
        return memory.getByte(null, data) & 255;
    }

    private static void check(boolean condition, String message) {
        if (!condition) {
            System.err.println(message);
            throw new AssertionError(message);
        }
    }
}
