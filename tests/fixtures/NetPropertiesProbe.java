import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.URI;

public class NetPropertiesProbe {
    private static void route(String address) {
        Proxy proxy = ProxySelector.getDefault().select(URI.create(address)).get(0);
        if (proxy == Proxy.NO_PROXY) {
            System.out.println(address + " direct");
        } else {
            InetSocketAddress socket = (InetSocketAddress) proxy.address();
            System.out.println(address + " " + proxy.type().name() + " "
                    + socket.getHostString() + " " + socket.getPort());
        }
    }

    public static void main(String[] args) {
        System.out.println(System.getProperty("http.proxyHost"));
        route("http://origin.invalid/");
        route("https://private.invalid/");
        route("ftp://origin.invalid/");
        route("socket://origin.invalid/");
        System.setProperty("http.proxyHost", "override.invalid");
        System.setProperty("http.proxyPort", "8000");
        route("http://origin.invalid/");
        route("http://localhost/");
        System.setProperty("http.nonProxyHosts", "");
        route("http://localhost/");
        System.setProperty("http.proxyHost", "");
        route("http://origin.invalid/");
        System.clearProperty("http.proxyHost");
        System.clearProperty("http.proxyPort");
        route("http://origin.invalid/");
    }
}
