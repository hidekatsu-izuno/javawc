import java.net.CookieHandler;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import java.util.Map;

public class HttpPortProbe {
    static final class Observer extends CookieHandler {
        int calls;
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers) {
            calls++;
            return Map.of();
        }
        public void put(URI uri, Map<String, List<String>> headers) {
            throw new AssertionError("No response expected");
        }
    }

    public static void main(String[] args) {
        Observer observer = new Observer();
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .cookieHandler(observer).build();
        for (String port : new String[] {"65536", "099999", "2147483647"}) {
            URI uri = URI.create("http://127.0.0.1:" + port + "/");
            HttpRequest request = HttpRequest.newBuilder(uri).build();
            System.out.println("built " + request.uri().getPort());
            for (boolean async : new boolean[] {false, true}) {
                try {
                    if (async) {
                        var result = client.sendAsync(request, HttpResponse.BodyHandlers.discarding());
                        System.out.println("future");
                        result.join();
                    } else {
                        client.send(request, HttpResponse.BodyHandlers.discarding());
                    }
                    throw new AssertionError("Expected a port error");
                } catch (Exception failure) {
                    for (Throwable t = failure; t != null; t = t.getCause()) {
                        System.out.println(t);
                    }
                }
                System.out.println("filters " + observer.calls);
            }
        }
    }
}
