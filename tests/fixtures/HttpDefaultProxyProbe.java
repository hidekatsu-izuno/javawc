import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.SocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.List;

public class HttpDefaultProxyProbe {
    private static class DirectSelector extends ProxySelector {
        int calls;

        @Override
        public List<Proxy> select(URI uri) {
            calls++;
            return List.of(Proxy.NO_PROXY);
        }

        @Override
        public void connectFailed(URI uri, SocketAddress address, IOException error) {
            throw new AssertionError(error);
        }
    }

    private static void route(String name, ProxySelector selector, String address) {
        Proxy proxy = selector.select(URI.create(address)).get(0);
        if (proxy == Proxy.NO_PROXY) {
            System.out.println(name + " direct");
        } else {
            var socket = (InetSocketAddress) proxy.address();
            System.out.println(name + " " + proxy.type().name() + " " + socket.getHostString() + " " + socket.getPort());
        }
    }

    private static void properties(ProxySelector selector) {
        System.out.println("default identity " + (selector == ProxySelector.getDefault()));
        route("launch property", selector, "http://origin.invalid/");
        System.out.println("property previous " + (System.setProperty("http.proxyPort", "0x1f90") != null));
        route("http", selector, "HTTP://origin.invalid/");
        route("loopback", selector, "http://127.1.2.3/");
        route("ipv6", selector, "http://[::1]/");
        route("fallback authority", selector, "http://a@host_name.invalid:3000/");
        System.setProperty("https.proxyHost", "secure.invalid");
        System.setProperty("http.nonProxyHosts", "*.SKIP.invalid|Start*|*middle*|literal*asterisk");
        route("https", selector, "https://origin.invalid/");
        route("suffix", selector, "https://service.skip.invalid/");
        route("prefix", selector, "http://Start-point.invalid/");
        route("infix", selector, "http://some-middle-host.invalid/");
        route("interior asterisk", selector, "http://literal-asterisk/");
        route("implicit IPv4 bypass", selector, "http://0.0.0.0/");
        System.setProperty("http.nonProxyHosts", "");
        route("empty bypass", selector, "http://127.1.2.3/");
        System.clearProperty("http.nonProxyHosts");
        System.clearProperty("http.proxyPort");
        route("default HTTP port", selector, "http://origin.invalid/");
        route("default HTTPS port", selector, "https://origin.invalid/");
        System.setProperty("http.proxyPort", "65536");
        try {
            route("bad port", selector, "http://origin.invalid/");
        } catch (IllegalArgumentException expected) {
            System.out.println("bad port " + expected.getMessage());
        }
        System.setProperty("proxyHost", "legacy.invalid");
        System.setProperty("proxyPort", "0100");
        System.setProperty("http.proxyPort", "invalid");
        route("alternate port", selector, "http://origin.invalid/");
        System.clearProperty("http.proxyHost");
        route("legacy", selector, "http://origin.invalid/");
        System.setProperty("ftpProxyHost", "ftp.invalid");
        route("legacy FTP", selector, "ftp://ftp-origin.invalid/");
        for (String key : List.of("proxyHost", "proxyPort", "https.proxyHost", "ftpProxyHost")) {
            System.clearProperty(key);
        }
        System.setProperty("socksProxyHost", "socks.invalid");
        route("SOCKS fallback", selector, "http://origin.invalid/");
        route("socket", selector, "socket://origin.invalid/");
        System.clearProperty("socksProxyHost");
        route("cleared", selector, "http://origin.invalid/");
        try {
            selector.select(URI.create("/relative"));
        } catch (IllegalArgumentException expected) {
            System.out.println("relative " + expected.getMessage());
        }
        try {
            selector.select(null);
        } catch (IllegalArgumentException expected) {
            System.out.println("null URI " + expected.getMessage());
        }
        try {
            selector.connectFailed(null, null, null);
        } catch (IllegalArgumentException expected) {
            System.out.println("connectFailed " + expected.getMessage());
        }
        String key = "javawc.property.probe";
        String units = String.valueOf((char) 0xd800);
        System.out.println("property UTF-16 " + (System.setProperty(key, units) == null)
                + " " + System.getProperty(key).equals(units) + " " + System.clearProperty(key).equals(units)
                + " " + System.getProperty(key, "missing"));
    }

    private static HttpRequest request(String uri) {
        return HttpRequest.newBuilder(URI.create(uri)).timeout(Duration.ofSeconds(6)).build();
    }

    private static String body(HttpClient client, HttpRequest request) throws Exception {
        return client.send(request, BodyHandlers.ofString()).body();
    }

    private static void wire(ProxySelector original, String proxyPort, String directPort, String tlsPort) throws Exception {
        System.setProperty("http.proxyHost", "127.0.0.1");
        System.setProperty("http.proxyPort", proxyPort);
        var inherited = HttpClient.newHttpClient();
        var remote = request("http://origin.invalid/forward?q=1");
        var local = request("http://127.0.0.1:" + directPort + "/direct?q=1");
        System.out.println("inherited " + inherited.proxy().isEmpty() + " " + body(inherited, remote));
        System.out.println("default bypass " + body(inherited, local));
        System.setProperty("http.nonProxyHosts", "");
        System.out.println("live property " + inherited.sendAsync(local, BodyHandlers.ofString()).join().body());
        var noProxy = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();
        System.out.println("explicit direct " + (noProxy.proxy().get() == HttpClient.Builder.NO_PROXY)
                + " " + body(noProxy, local));
        var replacement = new DirectSelector();
        ProxySelector.setDefault(replacement);
        var changed = HttpClient.newHttpClient();
        ProxySelector.setDefault(null);
        var disabled = HttpClient.newHttpClient();
        System.out.println("global replaced " + (ProxySelector.getDefault() == null) + " " + changed.proxy().isEmpty()
                + " " + body(changed, local) + " " + replacement.calls);
        System.out.println("global disabled " + body(disabled, local));
        System.out.println("retained original " + body(inherited, remote));
        ProxySelector.setDefault(original);
        System.setProperty("https.proxyHost", "127.0.0.1");
        System.setProperty("https.proxyPort", proxyPort);
        var secure = request("https://127.0.0.1:" + tlsPort + "/secret?q=1");
        var tunneled = HttpClient.newHttpClient().send(secure, BodyHandlers.ofString());
        System.out.println("inherited tunnel " + tunneled.version() + " " + tunneled.sslSession().isPresent()
                + " " + tunneled.body());
        System.clearProperty("http.nonProxyHosts");
        var bypass = HttpClient.newHttpClient().send(secure, BodyHandlers.ofString());
        System.out.println("HTTPS bypass " + bypass.version() + " " + bypass.body());
    }

    public static void main(String[] args) throws Exception {
        ProxySelector original = ProxySelector.getDefault();
        properties(original);
        if (args.length != 0) wire(original, args[0], args[1], args[2]);
    }
}
