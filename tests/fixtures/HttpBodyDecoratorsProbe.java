import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.HttpResponse.BodySubscriber;
import java.net.http.HttpResponse.BodySubscribers;
import java.nio.ByteBuffer;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.Flow;

public class HttpBodyDecoratorsProbe {
    static final class Subscription implements Flow.Subscription {
        long demand;
        int cancellations;

        public void request(long count) {
            demand += count;
        }

        public void cancel() {
            cancellations++;
        }
    }

    static final class Sink implements BodySubscriber<Integer> {
        final CompletableFuture<Integer> body = new CompletableFuture<>();
        int lookups;
        int bytes;
        int completions;
        int failures;
        List<ByteBuffer> last;
        Flow.Subscription subscription;

        public CompletionStage<Integer> getBody() {
            lookups++;
            return body;
        }

        public void onSubscribe(Flow.Subscription value) {
            subscription = value;
            value.request(1);
        }

        public void onNext(List<ByteBuffer> value) {
            last = value;
            for (ByteBuffer buffer : value) {
                bytes += buffer.remaining();
            }
        }

        public void onError(Throwable error) {
            failures++;
            body.completeExceptionally(error);
        }

        public void onComplete() {
            completions++;
            body.complete(bytes);
        }
    }

    private static Throwable underlying(Throwable error) {
        while (error.getCause() != null) {
            error = error.getCause();
        }
        return error;
    }

    private static void failure(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " unexpectedly succeeded");
        } catch (RuntimeException error) {
            Throwable cause = underlying(error);
            System.out.println(label + " " + cause.getClass().getSimpleName() + " " + cause.getMessage());
        }
    }

    private static void mapping() {
        Sink source = new Sink();
        int[] maps = {0};
        var mapped = BodySubscribers.mapping(source, size -> {
            maps[0]++;
            return "mapped=" + size;
        });
        var first = mapped.getBody().toCompletableFuture();
        var second = mapped.getBody().toCompletableFuture();
        System.out.println("mapping pending " + first.isDone() + " " + source.lookups + " " + maps[0]);
        Subscription subscription = new Subscription();
        mapped.onSubscribe(subscription);
        mapped.onNext(List.of(ByteBuffer.wrap(new byte[3])));
        mapped.onComplete();
        System.out.println("mapping complete " + first.join() + " " + second.join() + " "
                + (first != second) + " " + maps[0] + " " + (source.subscription == subscription)
                + " " + subscription.demand);

        Sink failedSource = new Sink();
        var failed = BodySubscribers.mapping(failedSource, size -> {
            throw new AssertionError("mapper ran on failure");
        }).getBody().toCompletableFuture();
        failedSource.onError(new IOException("upstream"));
        failure("mapping upstream error", failed::join);
        Sink brokenMapper = new Sink();
        var broken = BodySubscribers.mapping(brokenMapper, size -> {
            throw new IllegalStateException("mapper");
        }).getBody().toCompletableFuture();
        brokenMapper.onComplete();
        failure("mapping callback error", broken::join);
    }

    private static void limiting() {
        Sink sink = new Sink();
        var limit = BodySubscribers.limiting(sink, 4);
        var stage = limit.getBody().toCompletableFuture();
        Subscription first = new Subscription();
        Subscription duplicate = new Subscription();
        limit.onSubscribe(first);
        limit.onSubscribe(duplicate);

        ByteBuffer positioned = ByteBuffer.wrap(new byte[6]);
        positioned.position(2);
        positioned.limit(4);
        var batch = List.of(positioned, ByteBuffer.wrap(new byte[1]));
        limit.onNext(batch);
        System.out.println("limit forwarded " + sink.bytes + " " + (sink.last == batch)
                + " " + positioned.position() + " " + positioned.limit() + " "
                + (stage == sink.body) + " " + (sink.subscription == first) + " "
                + first.demand + " " + duplicate.cancellations);
        limit.onNext(List.of(ByteBuffer.wrap(new byte[2])));
        limit.onNext(batch);
        limit.onError(new IOException("late"));
        limit.onComplete();
        Subscription late = new Subscription();
        limit.onSubscribe(late);
        failure("limit overflow", stage::join);
        System.out.println("limit terminal " + sink.bytes + " " + sink.failures + " "
                + sink.completions + " " + first.cancellations + " " + late.cancellations);

        var exact = BodySubscribers.limiting(new Sink(), 2);
        exact.onSubscribe(new Subscription());
        exact.onNext(List.of(positioned));
        exact.onComplete();
        System.out.println("limit exact " + exact.getBody().toCompletableFuture().join());
        failure("limit negative", () -> BodySubscribers.limiting(new Sink(), -17));
        failure("limit null", () -> BodyHandlers.limiting(null, -1));
    }

    private static HttpRequest request(String host, String path) {
        return HttpRequest.newBuilder(URI.create(host + path)).timeout(Duration.ofSeconds(7)).build();
    }

    private static void roundTrip(String port) throws IOException, InterruptedException {
        String host = "http://127.0.0.1:" + port;
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var get = request(host, "/body");
        System.out.println("http exact " + client.send(get,
                BodyHandlers.limiting(BodyHandlers.ofString(), 5)).body());
        System.out.println("http mapped " + client.send(get, ignored ->
                BodySubscribers.mapping(BodySubscribers.limiting(BodySubscribers.ofByteArray(), 5),
                        bytes -> bytes.length)).body());
        failure("http async overflow", () ->
                client.sendAsync(get, BodyHandlers.limiting(BodyHandlers.ofString(), 4)).join());
        try {
            client.send(get, BodyHandlers.limiting(BodyHandlers.ofString(), 0));
            System.out.println("http sync overflow unexpectedly succeeded");
        } catch (IOException error) {
            Throwable cause = underlying(error);
            System.out.println("http sync overflow " + cause.getClass().getSimpleName() + " " + cause.getMessage());
        }
        System.out.println("http empty " + client.send(request(host, "/empty"),
                BodyHandlers.limiting(BodyHandlers.ofString(), 0)).body().isEmpty());
    }

    public static void main(String[] args) throws IOException, InterruptedException {
        mapping();
        limiting();
        if (args.length != 0) {
            roundTrip(args[0]);
        }
    }
}
