import java.net.Inet4Address;
import java.net.Inet6Address;
import java.net.InetAddress;

public class InetAddressPredicatesProbe {
    private static void check(String input) throws Exception {
        InetAddress address = InetAddress.getByName(input);
        System.out.println(input + ":" + (address instanceof Inet4Address ? "4" : "6")
                + ":" + (address.isAnyLocalAddress() ? "A" : "-")
                + (address.isLoopbackAddress() ? "B" : "-")
                + (address.isLinkLocalAddress() ? "L" : "-")
                + (address.isSiteLocalAddress() ? "S" : "-")
                + (address.isMulticastAddress() ? "M" : "-")
                + (address.isMCGlobal() ? "G" : "-")
                + (address.isMCNodeLocal() ? "N" : "-")
                + (address.isMCLinkLocal() ? "L" : "-")
                + (address.isMCSiteLocal() ? "S" : "-")
                + (address.isMCOrgLocal() ? "O" : "-")
                + (address instanceof Inet6Address && ((Inet6Address) address).isIPv4CompatibleAddress()
                        ? "C" : "-"));
    }

    public static void main(String[] args) throws Exception {
        for (String literal : new String[] {
                "0.0.0.0", "0.0.0.1", "126.255.255.255", "127.0.0.1", "127.255.255.255", "128.0.0.0",
                "169.253.255.255", "169.254.0.0", "169.254.255.255", "169.255.0.0",
                "10.0.0.0", "172.15.255.255", "172.16.0.0", "172.31.255.255", "172.32.0.0", "192.168.1.1",
                "223.255.255.255", "224.0.0.0", "224.0.0.255", "224.0.1.0", "238.255.255.255", "239.0.0.0",
                "239.191.255.255", "239.192.0.0", "239.195.255.255", "239.196.0.0", "239.255.0.1", "240.0.0.0",
                "::", "::1", "::2", "::127.1.2.3", "::ffff:127.1.2.3", "100::1", "2001:db8::1", "fc00::1",
                "fe7f::1", "fe80::1", "febf::1", "fec0::1", "feff::1", "ff00::1", "ff01::1", "ff02::1",
                "ff05::1", "ff08::1", "ff0e::1", "fffe::1", "ff0f::1"
        }) {
            check(literal);
        }
        InetAddress local = InetAddress.getByAddress(new byte[] {127, 1, 2, 3});
        local.getAddress()[0] = 7;
        System.out.println("unchanged=" + local.isLoopbackAddress());
        System.out.println("reflect4=" + Inet4Address.class.getDeclaredMethod("isLoopbackAddress").invoke(local));
        System.out.println("reflect6=" + InetAddress.class.getDeclaredMethod("isLoopbackAddress")
                .invoke(InetAddress.getByName("::1")));
    }
}
