import java.io.IOException;
import java.net.CookieHandler;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletionException;

public class HttpCookieHandlerProbe {
    private static class Handler extends CookieHandler {
        final List<String> events = new ArrayList<>();
        String session = "initial";

        @Override
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers)
                throws IOException {
            String path = uri.getPath();
            if (path.equals("/bad-get")) {
                throw new IOException("cookie lookup failed");
            }
            events.add("get " + path + " " + headers.get("x-FiXtUrE") + " "
                    + headers.containsKey("Cookie") + " " + immutable(headers));
            return Map.of(
                    "cOoKiE", List.of("session=" + session, "extra=1", "bad=broken\nvalue"),
                    "Cookie2", List.of("version=1"),
                    "X-Ignored", List.of("absent"));
        }

        @Override
        public void put(URI uri, Map<String, List<String>> headers) throws IOException {
            String path = uri.getPath();
            if (path.equals("/bad-put")) {
                throw new IOException("cookie update failed");
            }
            List<String> cookies = headers.get("SET-cookie");
            events.add("put " + path + " " + cookies + " " + immutable(headers));
            if (cookies != null) {
                try {
                    cookies.add("forbidden");
                    events.add("mutable values");
                } catch (UnsupportedOperationException expected) {
                    events.add("immutable values");
                }
                session = "redirected";
            }
        }

        private static boolean immutable(Map<String, List<String>> headers) {
            try {
                headers.put("forbidden", List.of("value"));
                return false;
            } catch (UnsupportedOperationException expected) {
                return true;
            }
        }
    }

    private static HttpRequest request(String server, String path) {
        return HttpRequest.newBuilder(URI.create(server + path))
                .header("X-Fixture", "sample").header("Cookie", "user=1").build();
    }

    public static void main(String[] args) throws Exception {
        Handler handler = new Handler();
        var builder = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL);
        HttpClient defaults = builder.build();
        System.out.println("default " + defaults.cookieHandler().isEmpty());
        System.out.println("builder identity " + (builder.cookieHandler(handler) == builder));
        HttpClient client = builder.build();
        Handler other = new Handler();
        HttpClient updated = builder.cookieHandler(other).build();
        System.out.println("snapshot " + (client.cookieHandler().get() == handler) + " "
                + (updated.cookieHandler().get() == other) + " " + defaults.cookieHandler().isEmpty());
        try {
            builder.cookieHandler(null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
        if (args.length == 0) {
            return;
        }

        String server = "http://127.0.0.1:" + args[0];
        var response = client.send(request(server, "/start"), BodyHandlers.ofString());
        System.out.println("redirect " + response.previousResponse().get().statusCode() + " " + response.body());
        var async = client.sendAsync(request(server, "/async"), BodyHandlers.ofString()).join();
        System.out.println("async " + async.body());
        for (String event : handler.events) {
            System.out.println(event);
        }

        try {
            client.send(request(server, "/bad-get"), BodyHandlers.discarding());
            throw new AssertionError("expected request callback failure");
        } catch (IOException error) {
            System.out.println("sync failure " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
        try {
            client.sendAsync(request(server, "/bad-put"), BodyHandlers.discarding()).join();
            throw new AssertionError("expected response callback failure");
        } catch (CompletionException error) {
            Throwable cause = error.getCause();
            System.out.println("async failure " + cause.getClass().getSimpleName() + " " + cause.getMessage());
        }
    }
}
