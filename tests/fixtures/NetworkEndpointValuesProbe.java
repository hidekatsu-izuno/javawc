import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.util.HashMap;
import java.util.Locale;

public class NetworkEndpointValuesProbe {
    private static void pair(InetSocketAddress left, InetSocketAddress right) {
        System.out.println(left + " / " + left.hashCode() + " / " + left.equals(right)
                + " / " + right.equals(left) + " / " + left.equals(null) + " / " + left.equals("host"));
        Proxy http = new Proxy(Proxy.Type.HTTP, left);
        Proxy other = new Proxy(Proxy.Type.HTTP, right);
        Proxy socks = new Proxy(Proxy.Type.SOCKS, left);
        HashMap<Proxy, String> map = new HashMap<>();
        map.put(http, "found");
        System.out.println(http + " / " + http.equals(other) + " / " + map.get(other)
                + " / " + http.equals(socks) + " / " + http.equals(Proxy.NO_PROXY)
                + " / " + http.equals(null) + " / " + http.equals(left)
                + " / " + (http.hashCode() == http.type().hashCode() + left.hashCode()));
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.forLanguageTag("tr-TR"));
        InetSocketAddress host = InetSocketAddress.createUnresolved("SITE.invalid", 443);
        pair(host, InetSocketAddress.createUnresolved("site.INVALID", 443));
        pair(host, InetSocketAddress.createUnresolved("site.invalid", 80));
        byte[] ip = {127, 0, 0, 1};
        InetSocketAddress resolved = new InetSocketAddress(InetAddress.getByAddress("SITE.invalid", ip), 443);
        pair(resolved, host);
        pair(host, resolved);
        pair(resolved, new InetSocketAddress(InetAddress.getByAddress("other", ip), 443));
        pair(new InetSocketAddress(InetAddress.getByAddress(ip), 0), resolved);
        byte[] v6 = new byte[16];
        v6[15] = 1;
        pair(new InetSocketAddress(InetAddress.getByAddress("test", v6), 65535),
                new InetSocketAddress(InetAddress.getByAddress(v6), 65535));
        Proxy custom = new Proxy(Proxy.Type.HTTP, host) {
            @Override public Type type() { return Type.SOCKS; }
            @Override public java.net.SocketAddress address() { return resolved; }
        };
        Proxy socks = new Proxy(Proxy.Type.SOCKS, resolved);
        System.out.println(custom + "/" + custom.equals(socks) + "/" + socks.equals(custom)
                + "/" + (custom.hashCode() == socks.hashCode()));
        Proxy direct = Proxy.NO_PROXY;
        System.out.println(direct + "/" + direct.equals(Proxy.NO_PROXY) + "/"
                + (direct.hashCode() == direct.type().hashCode()));
    }
}
