import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Flow.Publisher;
import java.util.concurrent.TimeUnit;

public class Http2PublisherPushProbe {
    private static String read(Publisher<List<ByteBuffer>> publisher) throws Exception {
        var subscriber = BodySubscribers.ofString(StandardCharsets.UTF_8);
        publisher.subscribe(subscriber);
        return subscriber.getBody().toCompletableFuture().get(10, TimeUnit.SECONDS);
    }

    public static void main(String[] args) throws Exception {
        String origin = (args.length > 1 ? "https" : "http") + "://127.0.0.1:" + args[0];
        var client = HttpClient.newHttpClient();
        var request = HttpRequest.newBuilder(URI.create(origin + "/late-publisher")).build();
        var promised = new CompletableFuture<CompletableFuture<HttpResponse<Publisher<List<ByteBuffer>>>>>();
        var response = client.sendAsync(request, BodyHandlers.ofPublisher(),
            (source, child, accept) -> promised.complete(accept.apply(BodyHandlers.ofPublisher())))
            .get(10, TimeUnit.SECONDS);
        System.out.println(response.version());
        System.out.println(promised.isDone());
        var release = HttpRequest.newBuilder(URI.create(origin + "/release"))
            .version(HttpClient.Version.HTTP_1_1).build();
        System.out.println(client.send(release, BodyHandlers.discarding()).statusCode());
        var child = promised.get(10, TimeUnit.SECONDS).get(10, TimeUnit.SECONDS);
        System.out.println(child.uri().getPath());
        System.out.println(read(child.body()));
        System.out.println(read(response.body()));
    }
}
