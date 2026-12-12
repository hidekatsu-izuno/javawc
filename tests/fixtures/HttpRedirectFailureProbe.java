import java.net.CookieHandler;
import java.net.URI;
import java.net.URISyntaxException;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import java.util.Map;

public class HttpRedirectFailureProbe {
    static class Observer extends CookieHandler {
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers) {
            if (uri.getPath().startsWith("/caf")) {
                return Map.of("Cookie", List.of("stage=redirect"));
            }
            return Map.of();
        }

        public void put(URI uri, Map<String, List<String>> headers) {
            if (headers.containsKey("X-Bytes")) {
                System.out.println("cookies " + headers.get("X-Bytes") + " " + headers.get("Location"));
            }
        }
    }

    static void describe(Throwable failure) {
        for (; failure != null; failure = failure.getCause()) {
            System.out.println(failure);
            if (failure instanceof URISyntaxException) {
                URISyntaxException syntax = (URISyntaxException) failure;
                System.out.println(syntax.getInput() + "|" + syntax.getReason() + "|" + syntax.getIndex());
            }
        }
    }

    static void response(HttpResponse<String> reply) {
        System.out.println(reply.statusCode());
        HttpResponse<String> first = reply.previousResponse().orElse(reply);
        String bytes = first.headers().firstValue("X-Bytes").orElse("");
        for (int i = 0; i < bytes.length(); i++) {
            System.out.println((int) bytes.charAt(i));
        }
        if (!bytes.isEmpty()) {
            System.out.println(first.headers().firstValue("Location").get());
            System.out.println(reply.uri().getRawPath());
            System.out.println(reply.body());
        }
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0] + "/redirect-test/";
        for (HttpClient.Redirect policy : HttpClient.Redirect.values()) {
            HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                    .version(HttpClient.Version.HTTP_1_1).followRedirects(policy)
                    .cookieHandler(new Observer()).build();
            for (String status : new String[] {"300", "301", "302", "303", "304", "307", "308",
                    "escape", "space", "scheme", "fragment", "bracket", "query", "latin", "valid", "extended",
                    "no-authority", "no-host", "empty-host", "bad-port", "large-port", "other-scheme"}) {
                HttpRequest request = HttpRequest.newBuilder(URI.create(base + status)).build();
                System.out.println(policy + " " + status);
                try {
                    response(client.send(request, HttpResponse.BodyHandlers.ofString()));
                } catch (Exception failure) {
                    describe(failure);
                }
                try {
                    response(client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join());
                } catch (Exception failure) {
                    describe(failure);
                }
            }
        }
    }
}
