import java.io.IOException;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.CompletionException;

public class HttpRedirectLimitProbe {
    private static void send(HttpClient client, String base, boolean async, String kind) throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + "/" + kind + "/1")).build();
        HttpResponse.BodyHandler<String> handler = HttpResponse.BodyHandlers.ofString();
        System.out.print(kind + " " + async);
        try {
            HttpResponse<String> response = async ? client.sendAsync(request, handler).join()
                    : client.send(request, handler);
            while (response != null) {
                System.out.print(" " + response.statusCode() + ":" + response.uri().getPath()
                        + ":" + response.body());
                response = response.previousResponse().orElse(null);
            }
            System.out.println();
        } catch (IOException | CompletionException | IllegalArgumentException ex) {
            for (Throwable error = ex; error != null; error = error.getCause()) {
                System.out.print(" " + error.getClass().getName() + " " + error.getMessage());
            }
            System.out.println();
        }
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0];
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(ProxySelector.of(null)).followRedirects(HttpClient.Redirect.ALWAYS).build();
        for (boolean async : new boolean[]{false, true}) {
            for (String kind : new String[]{"chain", "missing", "bad"}) {
                send(client, base, async, kind);
            }
            System.setProperty("jdk.httpclient.redirects.retrylimit", "2");
        }
    }
}
