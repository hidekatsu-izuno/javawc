import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.Optional;

public class HttpSentRequestProbe {
    private static void inspect(HttpRequest original, HttpResponse<String> response) {
        HttpRequest sent = response.request();
        System.out.println(sent.getClass().getName() + " " + sent.getClass().getModifiers()
                + " " + sent.getClass().getSuperclass().getName());
        System.out.println((sent != original) + " " + (sent == response.request())
                + " " + sent.equals(original) + " " + response.uri().equals(sent.uri()));
        System.out.println(sent.method() + " " + sent.uri().getPath() + " " + sent.timeout()
                + " " + sent.version() + " " + sent.headers().allValues("X-Probe"));
        System.out.println((sent.headers() == sent.headers()) + " "
                + (sent.bodyPublisher() == sent.bodyPublisher()) + " "
                + (sent.timeout() == sent.timeout()) + " " + (sent.version() == sent.version()));
        var before = original.headers();
        var after = sent.headers();
        if (!before.map().isEmpty()) {
            System.out.println("headers " + (before == after) + "/"
                    + (before.map().keySet().iterator().next() == after.map().keySet().iterator().next())
                    + "/" + (before.allValues("X-Probe") == after.allValues("X-Probe"))
                    + "/" + (before.firstValue("X-Probe").get() == after.firstValue("X-Probe").get())
                    + "/" + (before.allValues("X-Probe").get(1) == after.allValues("X-Probe").get(1)));
        }
        System.out.println(response.statusCode() + " " + response.body());
    }

    public static void main(String[] args) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var builder = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + "/sent"));
        var handler = HttpResponse.BodyHandlers.ofString();
        var get = builder.build();
        inspect(get, client.send(get, handler));
        var post = builder.POST(HttpRequest.BodyPublishers.ofString("body"))
                .version(HttpClient.Version.HTTP_1_1).timeout(Duration.ofSeconds(20))
                .header("X-Probe", "first").header("X-Probe", "second").build();
        var response = client.sendAsync(post, handler).join();
        inspect(post, response);
        inspect(response.request(), client.send(response.request(), handler));
        var user = new HttpRequest() {
            final HttpHeaders fields = HttpHeaders.of(
                    Map.of("X-Probe", List.of(" one ", "two")), (k, v) -> true);
            public String method() { return "GET"; }
            public URI uri() { return get.uri(); }
            public HttpHeaders headers() { return fields; }
            public Optional<BodyPublisher> bodyPublisher() { return Optional.empty(); }
            public Optional<Duration> timeout() { return Optional.empty(); }
            public boolean expectContinue() { return false; }
            public Optional<HttpClient.Version> version() { return Optional.empty(); }
        };
        inspect(user, client.send(user, handler));
    }
}
