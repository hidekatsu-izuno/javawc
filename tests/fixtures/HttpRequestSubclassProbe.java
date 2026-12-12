import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.Optional;

public class HttpRequestSubclassProbe {
    private static final class Request extends HttpRequest {
        private final URI address;
        private final StringBuilder trace = new StringBuilder();
        private final BodyPublisher payload = BodyPublishers.ofString("data");
        private String verb = "POST";
        private Duration timeout = Duration.ofSeconds(2);
        private HttpHeaders headers = HttpHeaders.of(
                Map.of("X-B", List.of("a", "b")), (name, value) -> true);
        private boolean expect;
        private boolean invalidBody;
        private boolean nullVersion;

        Request(URI address) {
            this.address = address;
        }

        @Override
        public String method() {
            trace.append('M');
            return verb;
        }

        @Override
        public URI uri() {
            trace.append('U');
            return address;
        }

        @Override
        public Optional<Duration> timeout() {
            trace.append('T');
            return Optional.ofNullable(timeout);
        }

        @Override
        public HttpHeaders headers() {
            trace.append('H');
            return headers;
        }

        @Override
        public boolean expectContinue() {
            trace.append('E');
            return expect;
        }

        @Override
        public Optional<BodyPublisher> bodyPublisher() {
            trace.append('B');
            if (invalidBody) {
                throw new IllegalStateException("body-publisher probe");
            }
            return "POST".equals(verb) ? Optional.of(payload) : Optional.empty();
        }

        @Override
        public Optional<HttpClient.Version> version() {
            trace.append('V');
            return nullVersion ? null : Optional.of(HttpClient.Version.HTTP_1_1);
        }
    }

    private static void test(String name, HttpClient client, Request request, boolean async) {
        System.out.print(name + "=");
        try {
            HttpResponse<String> response = async
                    ? client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join()
                    : client.send(request, HttpResponse.BodyHandlers.ofString());
            HttpRequest sent = response.request();
            HttpResponse<String> previous = response.previousResponse().orElse(null);
            System.out.println(request.trace + ":" + (sent == request) + ":" + sent.method()
                    + ":" + (sent.bodyPublisher().orElse(null) == request.payload)
                    + ":" + sent.uri().getPath() + ":" + response.uri().getPath()
                    + ":" + sent.timeout().orElse(null) + ":" + sent.version().orElse(null)
                    + ":" + sent.expectContinue()
                    + ":" + (previous == null ? "-" : (previous.request() == request)
                        + "/" + previous.request().uri().getPath()) + ":" + response.body());
        } catch (Exception failure) {
            System.out.println(request.trace + ":" + failure.getClass().getSimpleName()
                    + ":" + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        HttpClient client = HttpClient.newBuilder()
                .followRedirects(HttpClient.Redirect.ALWAYS).build();
        if (args.length == 0) {
            // Every case fails before transport. A null URI catches methods
            // accepted by the token check without opening a connection.
            for (String verb : new String[] { "", "bad\tmethod", "connect", "CONNECT" }) {
                for (boolean async : new boolean[] {false, true}) {
                    Request request = new Request(null);
                    request.verb = verb;
                    test("method-" + verb + "-" + async, client, request, async);
                }
            }
            Request connect = new Request(URI.create("https://example.org/"));
            connect.verb = "CONNECT";
            test("unsupported", client, connect, true);
            return;
        }
        String base = args[0];
        URI echo = URI.create(base + "/echo");
        test("sync", client, new Request(echo), false);
        test("redirect", client, new Request(URI.create(base + "/redirect")), true);

        Request streaming = new Request(URI.create(base + "/continue"));
        streaming.expect = true;
        test("continue", client, streaming, true);

        Request implicit = new Request(echo);
        implicit.verb = null;
        test("implicit", client, implicit, true);

        Request method = new Request(echo);
        method.verb = "bad\tmethod";
        test("invalid-method", client, method, true);

        Request timeout = new Request(echo);
        timeout.timeout = Duration.ZERO;
        test("zero-timeout", client, timeout, true);
        test("invalid-uri", client, new Request(URI.create("ftp://localhost/echo")), true);

        Request restricted = new Request(echo);
        restricted.headers = HttpHeaders.of(Map.of("host", List.of("example.test")),
                (name, value) -> true);
        test("restricted-header", client, restricted, true);
        test("null-uri", client, new Request(null), true);

        Request body = new Request(echo);
        body.invalidBody = true;
        test("throwing-accessor", client, body, true);

        Request version = new Request(echo);
        version.nullVersion = true;
        test("async-null-version", client, version, true);
        Request syncVersion = new Request(echo);
        syncVersion.nullVersion = true;
        test("sync-null-version", client, syncVersion, false);

        Request connect = new Request(echo);
        connect.verb = "CONNECT";
        test("connect-method", client, connect, true);
    }
}
