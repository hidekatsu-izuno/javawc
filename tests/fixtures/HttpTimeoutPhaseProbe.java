import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.concurrent.CompletionException;

public class HttpTimeoutPhaseProbe {
    static void send(HttpClient client, String url, int timeout, boolean async, boolean custom)
            throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(url))
                .timeout(Duration.ofMillis(timeout)).build();
        HttpResponse.BodyHandler<Void> handler = custom
                ? info -> HttpResponse.BodySubscribers.discarding()
                : HttpResponse.BodyHandlers.discarding();
        try {
            if (async) {
                client.sendAsync(request, handler).join();
            } else {
                client.send(request, handler);
            }
            throw new AssertionError("Expected timeout");
        } catch (IOException | CompletionException failure) {
            for (Throwable t = async ? failure.getCause() : failure; t != null; t = t.getCause()) {
                System.out.println(t.getClass().getName() + " " + t.getMessage());
            }
        }
    }

    private static HttpClient client(int timeout) {
        return HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .connectTimeout(Duration.ofMillis(timeout)).build();
    }

    public static void main(String[] args) throws Exception {
        String endpoint = "://127.0.0.1:" + args[0] + "/";
        HttpClient shortConnect = client(350);
        HttpClient longConnect = client(4000);
        for (boolean async : new boolean[]{false, true}) {
            System.out.println("tls-connect " + async);
            send(shortConnect, "https" + endpoint, 1400, async, false);
            System.out.println("tls-request " + async);
            send(longConnect, "https" + endpoint, 350, async, false);
            System.out.println("response " + async);
            send(shortConnect, "http" + endpoint, 500, async, false);
            System.out.println("custom " + async);
            send(shortConnect, "https" + endpoint, 1400, async, true);
        }
    }
}
