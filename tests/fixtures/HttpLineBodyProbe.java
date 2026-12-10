import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscriber;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.Flow;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class HttpLineBodyProbe {
    static final class Feed implements Flow.Subscription {
        final BodySubscriber<Stream<String>> body;
        final byte[][] chunks;
        int position;
        long requests;
        int cancellations;

        Feed(BodySubscriber<Stream<String>> body, byte[]... chunks) {
            this.body = body;
            this.chunks = chunks;
        }

        public void request(long count) {
            requests += count;
            if (position < chunks.length) {
                body.onNext(List.of(ByteBuffer.wrap(chunks[position++])));
            } else if (position == chunks.length) {
                position++;
                body.onComplete();
            }
        }

        public void cancel() {
            cancellations++;
        }
    }

    private static byte[] bytes(String text) {
        return text.getBytes(StandardCharsets.UTF_8);
    }

    private static void direct() {
        var utf8 = BodySubscribers.ofLines(StandardCharsets.UTF_8);
        var firstBody = utf8.getBody().toCompletableFuture();
        var source = new Feed(utf8, bytes("first\r"),
                new byte[] {'\n', '\r', (byte) 0xf0, (byte) 0x9f},
                new byte[] {(byte) 0xa6, (byte) 0x80, '\n', (byte) 0xed, (byte) 0xa0},
                new byte[] {(byte) 0x80, 'z'});
        utf8.onSubscribe(source);
        System.out.println("early " + firstBody.isDone() + " " + source.position);
        try (var lines = firstBody.join()) {
            System.out.println("UTF-8 " + lines.collect(Collectors.joining("|")) + " " + source.requests);
        }

        var utf16 = BodySubscribers.ofLines(StandardCharsets.UTF_16LE);
        var wide = new Feed(utf16, new byte[] {'P'}, new byte[] {0, '\r'},
                new byte[] {0, '\n', 0, (byte) 0xa9}, new byte[] {3});
        utf16.onSubscribe(wide);
        try (var lines = utf16.getBody().toCompletableFuture().join()) {
            System.out.println("UTF-16LE " + lines.collect(Collectors.joining("|")));
        }

        var closing = BodySubscribers.ofLines(StandardCharsets.UTF_8);
        var active = new Feed(closing, bytes("ready\n"), bytes("unconsumed\n"));
        closing.onSubscribe(active);
        var closeBody = closing.getBody().toCompletableFuture().join();
        closeBody.close();
        closeBody.close();
        System.out.println("close " + active.requests + " " + active.cancellations);

        var failing = BodySubscribers.ofLines(StandardCharsets.UTF_8);
        failing.onSubscribe(new Feed(failing, bytes("partial")));
        failing.onError(new IOException("line failure"));
        try (var lines = failing.getBody().toCompletableFuture().join()) {
            lines.iterator().hasNext();
            System.out.println("read error unexpectedly succeeded");
        } catch (UncheckedIOException error) {
            System.out.println("read error " + error.getCause().getMessage() + " "
                    + error.getCause().getCause().getMessage());
        }
    }

    private static HttpRequest request(String server, String route) {
        return HttpRequest.newBuilder(URI.create(server + route)).timeout(Duration.ofSeconds(8)).build();
    }

    private static void network(String port) throws IOException, InterruptedException {
        String server = "http://127.0.0.1:" + port;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        try (var lines = client.send(request(server, "/stream"), BodyHandlers.ofLines()).body()) {
            var iterator = lines.iterator();
            System.out.println("first before EOF " + iterator.next());
            client.send(request(server, "/release"), BodyHandlers.discarding());
            StringBuilder rest = new StringBuilder();
            while (iterator.hasNext()) {
                rest.append('[').append(iterator.next()).append(']');
            }
            System.out.println("line tail " + rest);
        }
        var future = client.sendAsync(request(server, "/fallback"), BodyHandlers.ofLines());
        try (var lines = future.join().body()) {
            System.out.println("fallback " + lines.collect(Collectors.joining("|")));
        }
        try (var lines = client.send(request(server, "/explicit"),
                info -> BodySubscribers.ofLines(StandardCharsets.UTF_16LE)).body()) {
            System.out.println("explicit " + lines.collect(Collectors.joining("|")));
        }
        try (var lines = client.send(request(server, "/close"), BodyHandlers.ofLines()).body()) {
            System.out.println("short circuit " + lines.findFirst().get());
        }
        System.out.println("connection closed "
                + client.send(request(server, "/cancelled"), BodyHandlers.ofString()).body());
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        direct();
        if (args.length != 0) {
            network(args[0]);
        }
    }
}
