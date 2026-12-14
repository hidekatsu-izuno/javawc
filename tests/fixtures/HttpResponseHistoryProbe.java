import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

public class HttpResponseHistoryProbe {
    private static void show(HttpResponse<String> response, HttpRequest original, String base) {
        while (response != null) {
            HttpRequest request = response.request();
            System.out.println(response.toString().replace("user@", "").replace(base, "server"));
            System.out.println("request " + (request == original) + " " + request.method()
                    + " " + request.uri().getRawPath() + " " + request.uri().equals(response.uri())
                    + " " + request.headers().firstValue("X-Test") + " " + request.timeout()
                    + " " + request.version() + " " + request.bodyPublisher().isPresent());
            System.out.println("stable " + (request == response.request()) + " "
                    + (request.bodyPublisher().orElse(null) == original.bodyPublisher().orElse(null)));
            System.out.println("headers " + (request.headers() == request.headers())
                    + " " + (original.headers() == original.headers())
                    + " " + (request.headers() == original.headers())
                    + " " + (request.headers().map() == request.headers().map()));
            System.out.println("names " + request.headers().map().keySet()
                    + " values " + request.headers().allValues("x-test"));
            if (request.headers().firstValue("x-mixed").isPresent()) {
                System.out.println("forwarded " + request.headers().allValues("X-Mixed") + " "
                        + response.headers().firstValue("X-Received-Origin") + " "
                        + response.headers().firstValue("X-Received-Mixed"));
            }
            if (response.previousResponse().isPresent()) {
                HttpRequest previous = response.previousResponse().get().request();
                System.out.println("shared " + (request.headers() == previous.headers())
                        + " " + (request.version() == previous.version()));
            }
            System.out.println("response " + response.statusCode() + " " + response.version()
                    + " " + response.body());
            response = response.previousResponse().orElse(null);
        }
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0];
        HttpClient client = HttpClient.newBuilder().followRedirects(HttpClient.Redirect.ALWAYS)
                .version(HttpClient.Version.HTTP_1_1).build();
        HttpRequest direct = HttpRequest.newBuilder(URI.create(base + "/done")).build();
        System.out.println("empty " + (direct.headers() == java.net.http.HttpHeaders.of(
                java.util.Map.of(), (name, value) -> true)));
        show(client.send(direct, HttpResponse.BodyHandlers.ofString()), direct, base);
        HttpRequest post = HttpRequest.newBuilder(URI.create(base + "/history"))
                .POST(HttpRequest.BodyPublishers.ofString("payload"))
                .version(HttpClient.Version.HTTP_1_1).timeout(Duration.ofSeconds(15))
                .header("X-Test", "post").header("x-TEST", "again").header("X-Other", "ok").build();
        show(client.send(post, HttpResponse.BodyHandlers.ofString()), post, base);
        HttpRequest changed = HttpRequest.newBuilder(URI.create(base + "/redirect-test/changed"))
                .header("X-Mixed", "first").header("Origin", "test").header("X-Mixed", "second")
                .version(HttpClient.Version.HTTP_1_1).build();
        show(client.sendAsync(changed, HttpResponse.BodyHandlers.ofString()).join(), changed, base);
        HttpRequest get = HttpRequest.newBuilder(URI.create(base + "/redirect-test/valid")).build();
        show(client.sendAsync(get, HttpResponse.BodyHandlers.ofString()).join(), get, base);
    }
}
