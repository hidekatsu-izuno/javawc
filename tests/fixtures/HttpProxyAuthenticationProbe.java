import java.io.IOException;
import java.net.Authenticator;
import java.net.InetSocketAddress;
import java.net.PasswordAuthentication;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.SocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;

public class HttpProxyAuthenticationProbe {
    private static final class Routes extends ProxySelector {
        private final Proxy first;
        private final Proxy other;

        Routes(String first, String other) {
            this.first = new Proxy(Proxy.Type.HTTP, new InetSocketAddress("127.0.0.1", Integer.parseInt(first)));
            this.other = new Proxy(Proxy.Type.HTTP, new InetSocketAddress("127.0.0.1", Integer.parseInt(other)));
        }

        @Override
        public List<Proxy> select(URI uri) {
            return List.of("second.invalid".equals(uri.getHost()) ? other : first);
        }

        @Override
        public void connectFailed(URI uri, SocketAddress address, IOException exception) {
            throw new AssertionError(exception);
        }
    }

    private static final class Credentials extends Authenticator {
        private final List<String> events = new ArrayList<>();
        private final boolean decline;

        Credentials(boolean decline) {
            this.decline = decline;
        }

        @Override
        protected PasswordAuthentication getPasswordAuthentication() {
            var url = getRequestingURL();
            String address = url == null ? "null" : url.toExternalForm()
                    + " " + url.getHost() + " " + url.getPort() + " " + url.getDefaultPort();
            events.add(getRequestorType().name() + " " + getRequestingHost() + " " + getRequestingPort()
                    + " " + getRequestingProtocol() + " " + getRequestingPrompt() + " " + getRequestingScheme()
                    + " " + (getRequestingSite() == null) + " " + address);
            if (decline) return null;
            String user = getRequestorType() == RequestorType.PROXY ? "proxy" : "origin";
            return new PasswordAuthentication(user, "secret".toCharArray());
        }
    }

    private static HttpRequest.Builder request(String address) {
        return HttpRequest.newBuilder(URI.create(address)).timeout(Duration.ofSeconds(8));
    }

    private static void show(String label, HttpResponse<String> response, int calls) {
        String chain = "";
        for (var previous = response.previousResponse(); previous.isPresent(); previous = previous.get().previousResponse()) {
            chain += " " + previous.get().statusCode();
        }
        System.out.println(label + " " + response.statusCode() + " " + response.version() + " " + response.body()
                + " tls=" + response.sslSession().isPresent() + " calls=" + calls + " prior=" + chain);
    }

    private static void tunnel(HttpClient client, HttpRequest request, Credentials credentials, String label)
            throws InterruptedException {
        try {
            show(label, client.send(request, BodyHandlers.ofString()), credentials.events.size());
        } catch (IOException expected) {
            System.out.println(label + " " + expected.getClass().getSimpleName() + " calls=" + credentials.events.size());
        }
    }

    public static void main(String[] args) throws Exception {
        var routes = new Routes(args[0], args[1]);
        var credentials = new Credentials(false);
        var builder = HttpClient.newBuilder().proxy(routes).followRedirects(HttpClient.Redirect.NORMAL);
        var noAuth = builder.build();
        var client = builder.authenticator(credentials).build();
        var forward = request("http://first.invalid/both").build();
        var other = request("http://second.invalid/inspect").build();
        var tls = request("https://127.0.0.1:" + args[2] + "/protected").build();
        show("no forward authenticator", noAuth.send(forward, BodyHandlers.ofString()), 0);
        show("forward", client.sendAsync(forward, BodyHandlers.ofString()).join(), credentials.events.size());
        show("forward cached", client.send(forward, BodyHandlers.ofString()), credentials.events.size());
        show("other endpoint", client.send(other, BodyHandlers.ofString()), credentials.events.size());
        tunnel(client, tls, credentials, "tunnel");
        tunnel(client, tls, credentials, "tunnel again");
        var manual = request("http://first.invalid/inspect").header("Proxy-Authorization", "Basic cHJveHk6c2VjcmV0").build();
        show("manual forward", noAuth.send(manual, BodyHandlers.ofString()), 0);
        int[] handled = {0};
        var unhandled = noAuth.sendAsync(tls, info -> {
            handled[0]++;
            return HttpResponse.BodySubscribers.ofString(java.nio.charset.StandardCharsets.UTF_8);
        }).join();
        show("CONNECT rejection handler", unhandled, handled[0]);
        var manualTunnel = request("https://127.0.0.1:" + args[2] + "/public")
                .header("Proxy-Authorization", "Basic cHJveHk6c2VjcmV0").build();
        show("manual tunnel", noAuth.send(manualTunnel, BodyHandlers.ofString()), 0);
        for (String event : credentials.events) System.out.println("callback " + event);
        var decline = new Credentials(true);
        try {
            show("declined", builder.authenticator(decline).build().send(forward, BodyHandlers.ofString()), decline.events.size());
        } catch (IOException expected) {
            System.out.println("declined " + expected.getMessage() + " calls=" + decline.events.size());
        }
    }
}
