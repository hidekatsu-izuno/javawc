import java.net.InetSocketAddress;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

public class HttpTimeoutRouteProbe {
    private static void checkSession(HttpClient client, String base) throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + "/session"))
                .timeout(Duration.ofSeconds(5)).build();
        HttpResponse<String> response = client.send(request, HttpResponse.BodyHandlers.ofString());
        System.out.println(response.version() + " " + response.body());
    }

    public static void main(String[] args) throws Exception {
        HttpClient h2 = HttpClient.newBuilder().version(HttpClient.Version.HTTP_2)
                .proxy(HttpClient.Builder.NO_PROXY).build();
        String base = "https://127.0.0.1:" + args[0];
        checkSession(h2, base);
        for (boolean async : new boolean[]{false, true}) {
            System.out.println("pooled " + async);
            HttpTimeoutPhaseProbe.send(h2, base + "/stall", 350, async, false);
            checkSession(h2, base);
        }
        for (int i = 1; i <= 2; i++) {
            InetSocketAddress address = new InetSocketAddress("127.0.0.1", Integer.parseInt(args[i]));
            for (boolean async : new boolean[]{false, true}) {
                HttpClient proxy = HttpClient.newBuilder().proxy(ProxySelector.of(address))
                        .connectTimeout(Duration.ofMillis(async ? 3500 : 350)).build();
                System.out.println("tunnel " + i + " " + async);
                HttpTimeoutPhaseProbe.send(proxy, base + "/stall", async ? 350 : 1500, async, false);
            }
        }
        for (int i = 3; i <= 4; i++) {
            InetSocketAddress address = new InetSocketAddress("127.0.0.1", Integer.parseInt(args[i]));
            HttpClient proxy = HttpClient.newBuilder().proxy(ProxySelector.of(address))
                    .connectTimeout(Duration.ofMillis(350)).build();
            System.out.println("delayed " + i);
            try {
                checkSession(proxy, base);
            } catch (java.net.http.HttpTimeoutException failure) {
                System.out.println(failure.getClass().getName());
            }
        }
    }
}
