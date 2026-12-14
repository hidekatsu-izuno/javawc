import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import javax.net.ssl.SSLSession;

public class CrossImageHttpOverridesProbe {
    static HttpRequest request;
    static HttpResponse<?> response;

    static void useRequest(HttpRequest value) { request = value; }
    static void useResponse(HttpResponse<?> value) { response = value; }

    private static void instantiate(String resource) throws Exception {
        try (InputStream in = CrossImageHttpOverridesProbe.class.getResourceAsStream(resource)) {
            var lookup = MethodHandles.lookup();
            lookup.ensureInitialized(lookup.defineClass(in.readAllBytes()));
        }
    }

    public static void main(String[] args) throws Exception {
        instantiate("/request.bin");
        System.out.println(request.method());
        instantiate("/response.bin");
        System.out.println(response.statusCode() + " " + response.body());
    }
}

class ImageRequest extends HttpRequest {
    static { CrossImageHttpOverridesProbe.useRequest(new ImageRequest()); }
    @Override public Optional<BodyPublisher> bodyPublisher() { return Optional.empty(); }
    @Override public String method() { return "APPLY"; }
    @Override public Optional<Duration> timeout() { return Optional.of(Duration.ofMillis(75)); }
    @Override public boolean expectContinue() { return true; }
    @Override public URI uri() { return URI.create("https://localhost/override"); }
    @Override public Optional<HttpClient.Version> version() { return Optional.of(HttpClient.Version.HTTP_2); }
    @Override public HttpHeaders headers() {
        return HttpHeaders.of(Map.of("x-custom", List.of("your request")), (name, value) -> true);
    }
}

class ImageResponse implements HttpResponse<String> {
    static { CrossImageHttpOverridesProbe.useResponse(new ImageResponse()); }
    @Override public int statusCode() { return 226; }
    @Override public HttpRequest request() { return HttpRequest.newBuilder(uri()).DELETE().build(); }
    @Override public Optional<HttpResponse<String>> previousResponse() { return Optional.empty(); }
    @Override public HttpHeaders headers() {
        return HttpHeaders.of(Map.of("X-Meta", List.of("your response")), (name, value) -> true);
    }
    @Override public String body() { return "from another image"; }
    @Override public Optional<SSLSession> sslSession() { return Optional.empty(); }
    @Override public URI uri() { return URI.create("https://localhost/response"); }
    @Override public HttpClient.Version version() { return HttpClient.Version.HTTP_1_1; }
}
