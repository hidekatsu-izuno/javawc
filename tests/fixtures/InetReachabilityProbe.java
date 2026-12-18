import java.net.*;

public class InetReachabilityProbe {
    private static void check(InetAddress target, NetworkInterface source, int ttl, int timeout)
            throws Exception {
        try {
            System.out.println(target.isReachable(source, ttl, timeout));
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        InetAddress v4 = InetAddress.getByName("127.0.0.1");
        InetAddress v6 = InetAddress.getByName("::1");
        NetworkInterface loop = NetworkInterface.getByInetAddress(v4);
        System.out.println(loop != null);
        for (InetAddress target : new InetAddress[] {v4, v6}) {
            System.out.println(target.isReachable(1000));
            check(target, null, 1, 1000);
            check(target, loop, 0, 1000);
            check(target, loop, 255, 1000);
        }
        try (MulticastSocket udp = new MulticastSocket((SocketAddress) null)) {
            check(v6, udp.getNetworkInterface(), 1, 1000);
        }
        check(v4, loop, -1, -1);
        check(v4, null, 0, -1);
        try {
            v4.isReachable(-1);
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
