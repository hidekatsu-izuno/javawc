import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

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
    }
}
