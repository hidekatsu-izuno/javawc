import java.net.InetAddress;
import java.net.InetSocketAddress;

public final class UnresolvedSocketAddressProbe {
    private static void fail(String host, int port) {
        try { InetSocketAddress.createUnresolved(host, port); }
        catch (IllegalArgumentException e) { System.out.println(e.getClass().getSimpleName() + ":" + e.getMessage()); }
    }

    private static void show(String host, int port) {
        InetSocketAddress address = InetSocketAddress.createUnresolved(host, port);
        System.out.println((address.getHostName() == host) + ":" + (address.getHostString() == host) + ":" +
            address.getHostString() + ":" + address.getPort() + ":" +
            address.isUnresolved() + ":" + (address.getAddress() == null));
    }

    public static void main(String[] args) throws Exception {
        show(new String("ExAmPlE.Invalid"), 65535);
        show("bad Ω [] host", 0);
        show("", 80);
        show("[::1]", 443);
        show("127.0.0.1", 1024);
        fail(null, 0);
        fail(null, -1);
        fail("host", -4);
        fail("host", 65536);
        fail("host", Integer.MIN_VALUE);
        InetSocketAddress wildcard = new InetSocketAddress(0);
        InetSocketAddress nullAddress = new InetSocketAddress((InetAddress) null, 9);
        System.out.println("wildcards:" + wildcard.isUnresolved() + ":" + wildcard.getHostString() +
            ":" + nullAddress.isUnresolved() + ":" + nullAddress.getHostString() + ":" + nullAddress.getPort());
        InetAddress raw = InetAddress.getByAddress("Supplied.Name", new byte[]{127, 0, 0, 1});
        InetSocketAddress resolved = new InetSocketAddress(raw, 8443);
        System.out.println("supplied:" + resolved.isUnresolved() + ":" + (resolved.getAddress() == raw) +
            ":" + resolved.getHostName() + ":" + resolved.getHostString());
        InetSocketAddress literal = new InetSocketAddress("127.0.0.1", 10);
        System.out.println("literal:" + literal.isUnresolved() + ":" + literal.getHostString() +
            ":" + literal.getAddress().getHostAddress());
        InetSocketAddress unknown = new InetSocketAddress("bad [] host", 11);
        System.out.println("failed resolution:" + unknown.isUnresolved() + ":" + (unknown.getAddress() == null) +
            ":" + unknown.getHostString());
    }
}
