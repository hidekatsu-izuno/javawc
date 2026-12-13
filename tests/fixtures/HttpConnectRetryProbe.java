import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.CompletionException;

public class HttpConnectRetryProbe {
    private static void send(HttpClient client, String url, boolean async) throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(url))
                .POST(HttpRequest.BodyPublishers.ofString("body")).build();
        try {
            if (async) {
                client.sendAsync(request, HttpResponse.BodyHandlers.discarding()).join();
            } else {
                client.send(request, HttpResponse.BodyHandlers.discarding());
            }
            throw new AssertionError("Unexpected connection");
        } catch (IOException | CompletionException failure) {
            for (Throwable t = async ? failure.getCause() : failure; t != null; t = t.getCause()) {
                System.out.println(t.getClass().getName() + " " + t.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        for (HttpClient.Version version : HttpClient.Version.values()) {
            HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                    .version(version).build();
            for (String scheme : new String[]{"http", "https"}) {
                String url = scheme + "://127.0.0.1:" + args[0] + "/";
                send(client, url, false);
                send(client, url, true);
            }
        }
    }
}
