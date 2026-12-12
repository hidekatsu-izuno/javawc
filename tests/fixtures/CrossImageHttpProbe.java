import java.io.IOException;
import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.net.CookieHandler;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.SocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.List;
import java.util.Map;

public class CrossImageHttpProbe {
    public interface Factory {
        HttpClient build();
        String counts();
    }

    public static final class Direct extends ProxySelector {
        private int calls;

        public List<Proxy> select(URI uri) {
            calls++;
            return List.of(Proxy.NO_PROXY);
        }

        public void connectFailed(URI uri, SocketAddress address, IOException ex) {
            throw new AssertionError(ex);
        }

        public int calls() { return calls; }
    }

    public static void main(String[] args) throws Exception {
        Class<?> body;
        try (InputStream in = CrossImageHttpProbe.class.getResourceAsStream("/factory.bin")) {
            body = MethodHandles.lookup().defineClass(in.readAllBytes());
        }
        Factory factory = (Factory) body.getConstructor().newInstance();
        HttpClient client = factory.build();
        String origin = "http://127.0.0.1:" + args[0];
        HttpRequest first = HttpRequest.newBuilder(URI.create(origin + "/start"))
                .timeout(Duration.ofMinutes(3)).build();
        HttpResponse<String> response = client.send(first, HttpResponse.BodyHandlers.ofString());
        System.out.println(response.previousResponse().get().statusCode() + "/" + response.statusCode()
                + "/" + response.body());
        HttpRequest second = HttpRequest.newBuilder(URI.create(origin + "/async"))
                .POST(HttpRequest.BodyPublishers.ofString("payload"))
                .timeout(Duration.ofMinutes(3)).build();
        HttpResponse<String> async = client.sendAsync(second, HttpResponse.BodyHandlers.ofString()).join();
        System.out.println(async.statusCode() + "/" + async.body());
        System.out.println(factory.counts());
    }
}

class RemoteClientFactory extends CookieHandler implements CrossImageHttpProbe.Factory {
    private final CrossImageHttpProbe.Direct selector = new CrossImageHttpProbe.Direct();
    private int reads;
    private int writes;
    private String value = "first";

    public RemoteClientFactory() {}

    public HttpClient build() {
        return HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).proxy(selector).cookieHandler(this).build();
    }

    public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers) {
        reads++;
        return Map.of("Cookie", List.of("stage=" + value));
    }

    public void put(URI uri, Map<String, List<String>> headers) {
        writes++;
        if (headers.containsKey("Set-Cookie")) value = "next";
    }

    public String counts() {
        return "cookies " + reads + "/" + writes + " selector " + (selector.calls() > 0);
    }
}
