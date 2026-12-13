import java.io.IOException;
import java.net.*;
import java.net.http.*;
import java.time.Duration;
import java.util.List;

public class HttpRoutePoolProbe {
    static class Routes extends ProxySelector {
        final Proxy first, second;
        Routes(String a, String b) {
            first = new Proxy(Proxy.Type.HTTP, new InetSocketAddress("127.0.0.1", Integer.parseInt(a)));
            second = new Proxy(Proxy.Type.HTTP, new InetSocketAddress("127.0.0.1", Integer.parseInt(b)));
        }
        public List<Proxy> select(URI uri) {
            String path = uri.getPath();
            if (path.startsWith("/direct")) return List.of(Proxy.NO_PROXY);
            return List.of(path.startsWith("/second") ? second : first);
        }
        public void connectFailed(URI uri, SocketAddress address, IOException failure) {
            throw new AssertionError(failure);
        }
    }

    static String send(HttpClient client, String address, boolean async) throws Exception {
        HttpRequest.Builder builder = HttpRequest.newBuilder(URI.create(address))
                .timeout(Duration.ofSeconds(8));
        if (async) builder.expectContinue(true).POST(HttpRequest.BodyPublishers.ofString("data"));
        HttpResponse<String> reply = async
                ? client.sendAsync(builder.build(), HttpResponse.BodyHandlers.ofString()).join()
                : client.send(builder.build(), HttpResponse.BodyHandlers.ofString());
        System.out.println(reply.statusCode() + " " + reply.version() + " " + reply.body());
        if (reply.sslSession().isPresent()) {
            var session = reply.sslSession().get();
            System.out.println(session.getPeerHost() + " " + (session.getPeerPort() == reply.uri().getPort()));
        }
        return reply.headers().firstValue("X-Connection").get();
    }

    public static void main(String[] args) throws Exception {
        String a = "https://127.0.0.1:" + args[0];
        String b = "https://127.0.0.1:" + args[1];
        Routes routes = new Routes(args[2], args[3]);
        HttpClient client = HttpClient.newBuilder().proxy(routes).version(HttpClient.Version.HTTP_1_1).build();
        String direct = send(client, a + "/direct", false);
        System.out.println("direct " + direct.equals(send(client, a + "/direct", true)));
        String tunnel = send(client, a + "/tunnel", false);
        System.out.println("isolated " + !direct.equals(tunnel));
        System.out.println("tunnel " + tunnel.equals(send(client, a + "/tunnel", true)));
        System.out.println("origin " + !tunnel.equals(send(client, b + "/tunnel", false)));
        System.out.println("proxy " + !tunnel.equals(send(client, a + "/second", false)));
        System.out.println("again " + tunnel.equals(send(client, a + "/close", false)));
        System.out.println("closed " + !tunnel.equals(send(client, a + "/tunnel", false)));
        String forward = send(client, "http://first.invalid/a", false);
        System.out.println("repeat " + forward.equals(send(client, "http://first.invalid/c", false)));
        System.out.println("forward " + forward.equals(send(client, "http://next.invalid/b", true)));
        System.out.println("other " + !forward.equals(send(client, "http://next.invalid/second", false)));
        System.out.println("back " + direct.equals(send(client, a + "/direct", false)));
        HttpClient preferred = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();
        String fallback = send(preferred, a + "/first", false);
        System.out.println("fallback " + fallback.equals(send(preferred, a + "/again", false)));
    }
}
