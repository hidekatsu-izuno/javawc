import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.time.Duration;
import java.util.Optional;

public class HttpRequestViewsProbe {
    private static void type(Object value) {
        Class<?> cls = value.getClass();
        System.out.println(cls.getName() + " " + cls.getModifiers() + " "
                + cls.getSuperclass().getName());
    }

    // Observe OpenJDK's getter allocation behavior for the same snapshot.
    private static void inspect(HttpRequest request) {
        type(request);
        var body = request.bodyPublisher();
        var version = request.version();
        var timeout = request.timeout();
        var headers = request.headers();
        System.out.println(request.method() + " " + request.uri() + " "
                + timeout + " " + version + " " + headers.allValues("X-Item"));
        System.out.println((body == request.bodyPublisher()) + " "
                + (timeout == request.timeout()) + " " + (version == request.version())
                + " " + (headers == request.headers()));
        if (body.isPresent()) {
            System.out.println(body.get().contentLength());
        } else {
            System.out.println((body == Optional.<HttpRequest.BodyPublisher>empty())
                    + " " + (timeout == Optional.<Duration>empty())
                    + " " + (version == Optional.<HttpClient.Version>empty()));
        }
    }

    public static void main(String[] args) {
        var builder = HttpRequest.newBuilder(URI.create("https://example.org/a"));
        type(builder);
        var empty = builder.build();
        inspect(empty);
        var post = builder.header("X-Item", "first").timeout(Duration.ofSeconds(2))
                .version(HttpClient.Version.HTTP_1_1)
                .POST(HttpRequest.BodyPublishers.ofString("post")).build();
        inspect(post);
        var copy = builder.copy();
        type(copy);
        var put = copy.PUT(HttpRequest.BodyPublishers.ofByteArray(new byte[7]))
                .header("X-Item", "second").version(HttpClient.Version.HTTP_2)
                .timeout(Duration.ofMillis(300)).uri(URI.create("https://example.org/b")).build();
        inspect(put);
        inspect(builder.GET().setHeader("X-Item", "changed").build());
        inspect(post);
        inspect(empty);
    }
}
