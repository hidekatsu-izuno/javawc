import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

public class Http2LatePushProbe {
    public static void main(String[] args) throws Exception {
        String origin = (args.length > 1 ? "https" : "http") + "://127.0.0.1:" + args[0];
        var client = HttpClient.newHttpClient();
        var initial = HttpRequest.newBuilder(URI.create(origin + "/late")).build();
        var promised = new CompletableFuture<CompletableFuture<HttpResponse<InputStream>>>();
        var response = client.sendAsync(initial, BodyHandlers.ofInputStream(),
            (source, request, accept) -> {
                if (request.uri().getPath().equals("/late-child")) {
                    promised.complete(accept.apply(BodyHandlers.ofInputStream()));
                }
            }).get(10, TimeUnit.SECONDS);
        try (var parent = response.body()) {
            System.out.println(response.version());
            System.out.println(promised.isDone());
            // The server holds the push until the streaming parent has been returned.
            var release = HttpRequest.newBuilder(URI.create(origin + "/release"))
                .version(HttpClient.Version.HTTP_1_1).build();
            System.out.println(client.send(release, BodyHandlers.discarding()).statusCode());
            var child = promised.get(10, TimeUnit.SECONDS).get(10, TimeUnit.SECONDS);
            try (var stream = child.body()) {
                System.out.println(child.request().uri().getPath());
                System.out.println(new String(stream.readAllBytes(), StandardCharsets.UTF_8));
            }
            System.out.println(new String(parent.readAllBytes(), StandardCharsets.UTF_8));
        }
    }
}
