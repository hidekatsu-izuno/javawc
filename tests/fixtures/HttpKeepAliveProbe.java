import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;

public class HttpKeepAliveProbe {
    static String base;

    static HttpClient client() {
        return HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .version(HttpClient.Version.HTTP_1_1).build();
    }

    static HttpRequest.Builder request(String path) {
        return HttpRequest.newBuilder(URI.create(base + path)).timeout(Duration.ofSeconds(8));
    }

    static String id(HttpResponse<?> response) {
        return response.headers().firstValue("X-Connection").get();
    }

    static String get(HttpClient client, String path) throws Exception {
        HttpResponse<String> reply = client.send(request(path).build(), BodyHandlers.ofString());
        System.out.println(path + " " + reply.body());
        return id(reply);
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("jdk.httpclient.connectionPoolSize", "1");
        System.setProperty("jdk.httpclient.keepalive.timeout", "2");
        base = "http://127.0.0.1:" + args[0];
        HttpClient preferred = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();
        String previous = "";
        for (int i = 0; i < 3; i++) {
            HttpResponse<String> result = preferred.send(request("/fallback").build(), BodyHandlers.ofString());
            System.out.println("fallback " + id(result).equals(previous) + " "
                    + result.headers().firstValue("X-Upgrade").get());
            previous = id(result);
        }
        HttpClient first = client();
        HttpClient second = client();
        String start = get(first, "/first");
        System.out.println("sync " + start.equals(get(first, "/second")));
        System.out.println("isolated " + !start.equals(get(second, "/other")));
        HttpRequest post = request("/post").expectContinue(true)
                .POST(HttpRequest.BodyPublishers.ofString("one")).build();
        HttpResponse<String> reply = first.sendAsync(post, BodyHandlers.ofString()).join();
        System.out.println("async " + start.equals(id(reply)) + " " + reply.body());
        for (String path : new String[] {"/chunk", "/empty", "/close"}) {
            System.out.println("same " + start.equals(get(first, path)));
        }
        System.out.println("reopened " + !start.equals(get(first, "/after")));
        HttpResponse<InputStream> held = first.send(request("/hold").build(), BodyHandlers.ofInputStream());
        try (InputStream body = held.body()) {
            System.out.println(body.read());
            System.out.println("busy " + !id(held).equals(get(first, "/release")));
            System.out.println(new String(body.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8));
        }
        String before = get(first, "/before");
        base = "http://127.0.0.1:" + args[1];
        String other = get(first, "/another");
        System.out.println("other origin " + other.equals(get(first, "/again")));
        base = "http://127.0.0.1:" + args[0];
        System.out.println("evicted " + !before.equals(get(first, "/return")));
        String idle = get(first, "/idle");
        get(second, "/wait-idle");
        System.out.println("expired " + !idle.equals(get(first, "/after-idle")));
    }
}
