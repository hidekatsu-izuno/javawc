import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.Flow;

public class HttpLiveInputStreamProbe {
    static final class Source implements Flow.Subscription {
        long demand;
        int cancellations;

        public void request(long count) {
            demand += count;
        }

        public void cancel() {
            cancellations++;
        }
    }

    private static ByteBuffer buffer(String contents) {
        return ByteBuffer.wrap(contents.getBytes(StandardCharsets.US_ASCII));
    }

    private static String text(byte[] bytes) {
        return new String(bytes, StandardCharsets.US_ASCII);
    }

    private static void direct() throws IOException {
        var subscriber = BodySubscribers.ofInputStream();
        var stage = subscriber.getBody().toCompletableFuture();
        System.out.println("early stream " + stage.isDone());
        var stream = stage.join();
        Source upstream = new Source();
        subscriber.onSubscribe(upstream);
        Source duplicate = new Source();
        subscriber.onSubscribe(duplicate);

        ByteBuffer first = buffer("xabc");
        first.position(1);
        subscriber.onNext(List.of(first, buffer("de").asReadOnlyBuffer()));
        int queued = stream.available();
        System.out.println("first byte " + queued + " " + (char) stream.read() + " "
                + stream.available() + " " + upstream.demand + " " + duplicate.cancellations);
        byte[] target = new byte[] {'_', '_', '_', '_', '_'};
        System.out.println("bulk " + stream.read(target, 1, 3) + " " + text(target));
        subscriber.onComplete();
        System.out.println("tail " + text(stream.readNBytes(2)) + " "
                + stream.read() + " " + stream.available());
        stream.close();

        var closed = BodySubscribers.ofInputStream();
        var closedStream = closed.getBody().toCompletableFuture().join();
        closedStream.close();
        var afterClose = new Source();
        closed.onSubscribe(afterClose);
        try {
            closedStream.read();
        } catch (IOException error) {
            System.out.println("closed before subscribe " + afterClose.cancellations
                    + " " + afterClose.demand + " " + error.getMessage());
        }

        var failed = BodySubscribers.ofInputStream();
        failed.onSubscribe(new Source());
        failed.onError(new IOException("upstream failure"));
        try {
            failed.getBody().toCompletableFuture().join().read();
        } catch (IOException error) {
            System.out.println("failed read " + error.getMessage() + " " + error.getCause().getMessage());
        }
    }

    private static HttpRequest request(String host, String path) {
        return HttpRequest.newBuilder(URI.create(host + path)).timeout(Duration.ofSeconds(8)).build();
    }

    private static void network(String port) throws IOException, InterruptedException {
        String host = "http://127.0.0.1:" + port;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        try (var buffered = client.send(request(host, "/stream"),
                BodyHandlers.buffering(BodyHandlers.ofInputStream(), 4)).body()) {
            System.out.println("first before EOF " + text(buffered.readNBytes(4)));
            client.send(request(host, "/release"), BodyHandlers.discarding());
            var tail = new ByteArrayOutputStream();
            System.out.println("buffered tail " + buffered.transferTo(tail) + " " + text(tail.toByteArray()));
        }

        try (var limited = client.sendAsync(request(host, "/small"),
                BodyHandlers.limiting(BodyHandlers.ofInputStream(), 5)).join().body()) {
            limited.read();
            System.out.println("over capacity unexpectedly succeeded");
        } catch (IOException error) {
            System.out.println("over capacity " + error.getMessage() + " " + error.getCause().getMessage());
        }

        var mapped = client.send(request(host, "/small"), ignored ->
                BodySubscribers.mapping(BodySubscribers.ofInputStream(), stream -> {
                    try (stream) {
                        return text(stream.readAllBytes());
                    } catch (IOException error) {
                        throw new UncheckedIOException(error);
                    }
                }));
        System.out.println("mapped stream " + mapped.body());
        try (var empty = client.send(request(host, "/empty"),
                BodyHandlers.buffering(BodyHandlers.ofInputStream(), 3)).body()) {
            System.out.println("empty stream " + empty.read());
        }
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        direct();
        if (args.length != 0) {
            network(args[0]);
        }
    }
}
