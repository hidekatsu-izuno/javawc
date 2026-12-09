package java.net;

import java.io.IOException;

public final class ReachabilityProbe {
    private static final byte[] LOOPBACK4 = {127, 0, 0, 1};
    private static final byte[] LOOPBACK6 = {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1};

    public static boolean ipv4() throws IOException {
        return new Inet4AddressImpl().probe(LOOPBACK4, 400, null, 4);
    }

    public static int scoped() {
        byte[] destination = {32, 1, 13, (byte) 184, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12};
        byte[] source = {(byte) 254, (byte) 128, 0, 0, 0, 0, 0, 0, 0, 1, 0, 2, 0, 3, 0, 4};
        try {
            return new Inet6AddressImpl().probe(destination, 6, 300, source, 3, 8) ? 1 : 0;
        } catch (ConnectException expected) {
            return -2;
        } catch (SocketException expected) {
            return -1;
        } catch (IOException expected) {
            return -3;
        }
    }

    public static void main(String[] args) throws IOException {
        Inet4AddressImpl v4 = new Inet4AddressImpl();
        Inet6AddressImpl v6 = new Inet6AddressImpl();
        if (v4.probe(new byte[16], 400, null, 0) || v4.probe(LOOPBACK4, -1, null, 0)) {
            throw new AssertionError("invalid IPv4 probe");
        }
        if (v6.probe(LOOPBACK4, -1, -1, null, 0, -1)) {
            throw new AssertionError("invalid dual-stack probe");
        }
        try {
            v6.probe(new byte[8], -1, 400, null, 0, -1);
            throw new AssertionError("short IPv6 destination");
        } catch (ArrayIndexOutOfBoundsException expected) {}
        try {
            v4.probe(LOOPBACK4, 400, new byte[2], 0);
            throw new AssertionError("short IPv4 source");
        } catch (ArrayIndexOutOfBoundsException expected) {}
        try {
            v4.probe(null, 400, null, 0);
            throw new AssertionError("null destination");
        } catch (NullPointerException expected) {}

        if (args.length != 0) {
            if (!ipv4() || !v4.probe(LOOPBACK4, 400, LOOPBACK4, 1)
                    || !v6.probe(LOOPBACK4, -1, 400, LOOPBACK4, 1, -1)
                    || !v6.probe(LOOPBACK6, 0, 400, LOOPBACK6, 1, 0)) {
                throw new AssertionError("loopback reachability");
            }
        }
        System.out.println("reachability ok");
    }
}

final class Inet4AddressImpl {
    boolean probe(byte[] addr, int timeout, byte[] ifaddr, int ttl) throws IOException {
        return isReachable0(addr, timeout, ifaddr, ttl);
    }

    private native boolean isReachable0(byte[] addr, int timeout, byte[] ifaddr, int ttl)
        throws IOException;
}

final class Inet6AddressImpl {
    boolean probe(byte[] addr, int scope, int timeout, byte[] ifaddr, int ttl, int sourceScope)
        throws IOException {
        return isReachable0(addr, scope, timeout, ifaddr, ttl, sourceScope);
    }

    private native boolean isReachable0(
        byte[] addr, int scope, int timeout, byte[] ifaddr, int ttl, int sourceScope
    ) throws IOException;
}

class SocketException extends IOException {
    SocketException(String message) { super(message); }
}

class ConnectException extends SocketException {
    ConnectException(String message) { super(message); }
}
