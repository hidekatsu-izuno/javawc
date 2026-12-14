import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.time.Duration;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Flow.Subscriber;

public class Http2RetryProbe {
    public static void main(String[] args) throws Exception {
        String mode = args[0];
        URI address = URI.create(args[1]);
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_2)
                .connectTimeout(Duration.ofSeconds(4)).build();
        if (mode.startsWith("pooled")) {
            var first = client.send(HttpRequest.newBuilder(address.resolve("/prime"))
                    .timeout(Duration.ofSeconds(4)).build(), HttpResponse.BodyHandlers.ofString());
            System.out.println("prime " + first.version() + " " + first.body());
        }
        var builder = HttpRequest.newBuilder(address).timeout(Duration.ofSeconds(4));
        if (mode.contains("post")) {
            builder.POST(new HttpRequest.BodyPublisher() {
                @Override public long contentLength() { return 4; }
                @Override public void subscribe(Subscriber<? super ByteBuffer> subscriber) {
                    System.out.println("subscribed");
                    HttpRequest.BodyPublishers.ofString("body").subscribe(subscriber);
                }
            });
        }
        try {
            var result = mode.endsWith("async")
                    ? client.sendAsync(builder.build(), HttpResponse.BodyHandlers.ofString()).join()
                    : client.send(builder.build(), HttpResponse.BodyHandlers.ofString());
            System.out.println(result.statusCode() + " " + result.version() + " " + result.body());
        } catch (Exception exception) {
            Throwable error = exception instanceof CompletionException ? exception.getCause() : exception;
            System.out.println(error.getClass().getSimpleName() + ": " + error.getMessage());
        }
    }
}
