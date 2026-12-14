import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.time.Duration;

public class HttpBuilderValidationProbe {
    static void check(Runnable operation) {
        try {
            operation.run();
            System.out.println("accepted");
        } catch (RuntimeException error) {
            System.out.println(error);
        }
    }

    public static void main(String[] args) {
        HttpRequest.Builder request = HttpRequest.newBuilder();
        check(request::build);
        check(() -> HttpRequest.newBuilder((URI) null));
        check(() -> request.uri(null));
        URI original = URI.create("https://example.org/start");
        request.uri(original);
        for (String text : new String[]{"relative", "//host/path", "FILE:///tmp/doc",
                "FTP://example.org/", "http:opaque", "https:/x?q=v#part",
                "http:///empty-host", "http://bad_host/", "http://bücher.de/"}) {
            URI invalid = URI.create(text);
            check(() -> HttpRequest.newBuilder(invalid));
            check(() -> request.uri(invalid));
            System.out.println("previous " + (request.build().uri() == original));
        }

        // Construction accepts a URI with a host even when the transport
        // cannot subsequently route an exchange to it.
        for (String text : new String[]{"http://host:65536/path", "http://host:9999999",
                "http://[fe80::1%eth0]/scope", "https://example.org/ü?q=1#part",
                "httP://EXAMPLE.ORG:80", "https://u:p@example.org/path"}) {
            URI accepted = URI.create(text);
            HttpRequest.Builder copy = HttpRequest.newBuilder(accepted).copy();
            System.out.println(copy.build().uri() + " " + (request.uri(accepted).build().uri() == accepted));
        }

        HttpClient.Builder client = HttpClient.newBuilder();
        request.timeout(Duration.ofSeconds(2));
        for (Duration duration : new Duration[]{null, Duration.ZERO, Duration.ofNanos(-1),
                Duration.ofSeconds(-61), Duration.ofNanos(1), Duration.ofSeconds(Long.MAX_VALUE)}) {
            check(() -> request.timeout(duration));
            check(() -> client.connectTimeout(duration));
            System.out.println(request.build().timeout());
        }
    }
}
