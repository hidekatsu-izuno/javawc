import java.net.InetAddress;
import java.util.Arrays;

public final class InetLocalHostProbe {
    public static void main(String[] ignored) throws Exception {
        InetAddress local = InetAddress.getLocalHost();
        InetAddress again = InetAddress.getLocalHost();
        System.out.println("local=" + local.getHostName() + ":" + local.getHostAddress()
                + ":" + (local == again) + ":"
                + Arrays.equals(local.getAddress(), InetAddress.getByName(local.getHostName()).getAddress()));

        byte[] ipv4 = {127, 0, 0, 1};
        InetAddress loopback = InetAddress.getByAddress(ipv4);
        InetAddress named = InetAddress.getByAddress("[provided.example]", ipv4);
        System.out.println("reverse=" + loopback.getHostName() + ":" + loopback.getCanonicalHostName()
                + ":" + (loopback.getHostName() == loopback.getHostName()));
        System.out.println("named=" + named.getHostName() + ":" + named.getCanonicalHostName()
                + ":" + named.toString());

        InetAddress numeric = InetAddress.getByName("255.255.255.255");
        System.out.println("numeric=" + numeric.getHostName() + ":" + numeric.getCanonicalHostName());
    }
}
