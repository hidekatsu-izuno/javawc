import java.io.IOException;
import java.net.CookieHandler;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.SocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

public class HttpProxyProbe {
    private static final class Selector extends ProxySelector {
        final List<String> calls = new ArrayList<>();
        final List<Proxy> routes;

        Selector(Proxy... routes) {
            this.routes = List.of(routes);
        }

        @Override
        public List<Proxy> select(URI uri) {
            calls.add(uri.toString());
            return routes;
        }

        @Override
        public void connectFailed(URI uri, SocketAddress address, IOException error) {
            throw new AssertionError(error);
        }
    }

    private static final class Cookies extends CookieHandler {
        int received;

        @Override
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers) {
            return Map.of("Cookie", List.of("routed=yes"));
        }

        @Override
        public void put(URI uri, Map<String, List<String>> headers) {
            received++;
        }
    }

    private static HttpRequest request(String uri) {
        return HttpRequest.newBuilder(URI.create(uri)).timeout(Duration.ofSeconds(8)).build();
    }

    private static void accessors() {
        var target = URI.create("http://127.0.0.1/");
        var address = new InetSocketAddress("127.0.0.1", 3030);
        var fixed = ProxySelector.of(address);
        var route = fixed.select(target).get(0);
        System.out.println("proxy values " + route.type().name() + " "
                + ((InetSocketAddress) route.address()).getPort() + " "
                + (fixed.select(URI.create("ftp://127.0.0.1/")).get(0) == Proxy.NO_PROXY)
                + " " + (HttpClient.Builder.NO_PROXY.select(target).get(0) == Proxy.NO_PROXY));
        System.out.println("enum " + Proxy.Type.valueOf("SOCKS").name() + " " + Proxy.Type.values().length);
        var builder = HttpClient.newBuilder();
        var defaults = builder.build();
        System.out.println("builder " + (builder.proxy(fixed) == builder));
        var selected = builder.build();
        builder.proxy(HttpClient.Builder.NO_PROXY);
        System.out.println("explicit " + defaults.proxy().isEmpty() + " " + (selected.proxy().get() == fixed));
        try {
            builder.proxy(null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
        try {
            fixed.select(URI.create("/relative"));
        } catch (IllegalArgumentException expected) {
            System.out.println("relative rejected " + expected.getMessage());
        } catch (NullPointerException expected) {
            System.out.println("relative rejected NullPointerException");
        }
        try {
            fixed.select(null);
        } catch (IllegalArgumentException expected) {
            System.out.println("null URI rejected " + expected.getMessage());
        } catch (NullPointerException expected) {
            System.out.println("null URI rejected NullPointerException");
        }
        try {
            fixed.connectFailed(null, address, new IOException());
            System.out.println("invalid connectFailed ignored");
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid connectFailed rejected " + expected.getMessage());
        }
    }

    private static void routes(String[] args) throws Exception {
        var address = new InetSocketAddress("127.0.0.1", Integer.parseInt(args[0]));
        var direct = request("http://127.0.0.1:" + args[1] + "/direct?q=1");
        var fixed = ProxySelector.of(address);
        var proxyClient = HttpClient.newBuilder().proxy(fixed).build();
        var forwarded = proxyClient.send(request("http://origin.invalid/forward?q=1"), BodyHandlers.ofString());
        System.out.println("forward " + forwarded.statusCode() + " " + forwarded.version() + " " + forwarded.body());

        var route = new Proxy(Proxy.Type.HTTP, address);
        var selector = new Selector(route);
        var cookies = new Cookies();
        var custom = HttpClient.newBuilder().proxy(selector).cookieHandler(cookies)
                .followRedirects(HttpClient.Redirect.NORMAL).build();
        String start = "http://origin.invalid/redirect";
        var redirected = custom.sendAsync(request(start), BodyHandlers.ofString()).join();
        System.out.println("redirect " + redirected.previousResponse().get().statusCode()
                + " " + redirected.body() + " " + (custom.proxy().get() == selector)
                + " " + selector.calls.size() + " " + selector.calls.get(0).equals(start) + " " + cookies.received);

        for (var each : List.of(new Selector(Proxy.NO_PROXY, route),
                new Selector(new Proxy(Proxy.Type.SOCKS, address), route))) {
            var client = HttpClient.newBuilder().proxy(each).build();
            System.out.println("direct " + client.send(direct, BodyHandlers.ofString()).body() + " " + each.calls.size());
        }
        if (args.length > 2) {
            var secure = request("https://127.0.0.1:" + args[2] + "/secret?q=1");
            for (var version : List.of(HttpClient.Version.HTTP_1_1, HttpClient.Version.HTTP_2)) {
                var client = HttpClient.newBuilder().proxy(fixed).version(version).build();
                var response = client.send(secure, BodyHandlers.ofString());
                System.out.println("tunnel " + response.version() + " " + response.sslSession().isPresent()
                        + " " + response.body());
                var directClient = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).version(version).build();
                var directSecure = directClient.send(secure, BodyHandlers.ofString());
                System.out.println("direct TLS " + directSecure.version() + " " + directSecure.sslSession().isPresent()
                        + " " + directSecure.body());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        accessors();
        if (args.length != 0) {
            routes(args);
        }
    }
}
